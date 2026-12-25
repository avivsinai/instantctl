use std::{
    future::Future,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde::Serialize;
use serde_json::Value;
use tokio::time::{Instant, sleep_until, timeout_at};

use crate::{Error, ErrorKind};

const FIRST_READBACK_PAUSE: Duration = Duration::from_millis(400);
const LONGEST_READBACK_PAUSE: Duration = Duration::from_secs(5);

/// The state this operation owns, and one write that requests that state.
pub trait Mutation: Sync {
    type State: Clone + PartialEq + Send + Sync;

    fn read(&self) -> impl Future<Output = Result<Self::State, Error>> + Send;
    fn write(&self, desired: &Self::State) -> impl Future<Output = Result<(), Error>> + Send;

    /// True when the portal shows the desired state for only a short time. The
    /// pause between readbacks then does not grow.
    fn is_short_lived(&self) -> bool {
        false
    }

    /// True for an action whose state shows everything that it changes. When the
    /// plan changes nothing and a fresh read agrees, the action is not sent.
    fn can_skip_matching_state(&self) -> bool {
        false
    }
}

#[derive(Debug, Serialize)]
pub struct Plan<S> {
    pub current: S,
    pub desired: S,
}

/// A resolved target and the plan bound to its mutation backend.
pub struct Prepared<M: Mutation> {
    pub backend: M,
    pub plan: Plan<M::State>,
    pub target: Value,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Verified,
    Unverified,
    RequestFailedStateMatches,
    Failed,
    /// The portal already had the desired state, so no change was sent.
    Unchanged,
}

#[derive(Debug, Serialize)]
pub struct Report<S> {
    pub outcome: Outcome,
    /// False when the write ended before a request that can change the portal.
    pub request_attempted: bool,
    pub observed: Option<S>,
    pub readback_attempts: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_error: Option<Error>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readback_error: Option<Error>,
}

impl<S> Report<S> {
    pub fn error_kind(&self) -> Option<ErrorKind> {
        match self.outcome {
            Outcome::Verified | Outcome::Unchanged => None,
            Outcome::Unverified => Some(ErrorKind::Unverified),
            Outcome::RequestFailedStateMatches | Outcome::Failed => Some(
                self.request_error
                    .as_ref()
                    .map_or(ErrorKind::General, |error| error.kind),
            ),
        }
    }
}

#[derive(Default)]
struct WriteTrace {
    portal_used: AtomicBool,
    change_sent: AtomicBool,
}

tokio::task_local! {
    static WRITE_TRACE: Arc<WriteTrace>;
}

/// Record that the current write used the portal client; `change` marks that it
/// sent a request that is not a GET.
pub(crate) fn note_portal_request(change: bool) {
    let _ = WRITE_TRACE.try_with(|trace| {
        trace.portal_used.store(true, Ordering::Relaxed);
        trace.change_sent.fetch_or(change, Ordering::Relaxed);
    });
}

/// Run one write until the deadline. Return its error, and whether it was
/// attempted. A write that does not use the portal client always counts as attempted.
pub(crate) async fn send_once(
    deadline: Instant,
    timed_out: Error,
    write: impl Future<Output = Result<(), Error>>,
) -> (Option<Error>, bool) {
    let trace = Arc::new(WriteTrace::default());
    let result = WRITE_TRACE
        .scope(Arc::clone(&trace), timeout_at(deadline, write))
        .await;
    let attempted =
        trace.change_sent.load(Ordering::Relaxed) || !trace.portal_used.load(Ordering::Relaxed);
    (result.unwrap_or(Err(timed_out)).err(), attempted)
}

/// Bound the single write and its readback polling by one monotonic deadline.
/// A refused write is not read back, and a rejected one is read back once.
pub async fn apply_once<M: Mutation>(
    mutation: &M,
    plan: &Plan<M::State>,
    timeout: Duration,
) -> Result<Report<M::State>, Error> {
    if timeout.is_zero() {
        return Err(Error::new(
            ErrorKind::Config,
            "mutation timeout must be greater than zero",
        ));
    }
    let deadline = Instant::now()
        .checked_add(timeout)
        .ok_or_else(|| Error::new(ErrorKind::Config, "mutation timeout is too large"))?;
    let (request_error, request_attempted) = send_once(
        deadline,
        Error::new(ErrorKind::General, "mutation request timed out"),
        async {
            if mutation.can_skip_matching_state()
                && plan.current == plan.desired
                && mutation.read().await? == plan.desired
            {
                return Ok(());
            }
            mutation.write(&plan.desired).await
        },
    )
    .await;
    let rejected = request_error.as_ref().is_some_and(|error| {
        matches!(
            error.kind,
            ErrorKind::Auth | ErrorKind::NotFound | ErrorKind::ClientError
        )
    });
    let mut report = Report {
        outcome: if request_error.is_some() {
            Outcome::Failed
        } else {
            Outcome::Unverified
        },
        request_attempted,
        observed: None,
        readback_attempts: 0,
        request_error,
        readback_error: None,
    };
    if !request_attempted {
        if report.request_error.is_none() {
            report.outcome = Outcome::Unchanged;
            report.observed = Some(plan.desired.clone());
        }
        return Ok(report);
    }

    let readback_started = Instant::now();
    while Instant::now() < deadline {
        report.readback_attempts += 1;
        let read_started = Instant::now();
        match timeout_at(deadline, mutation.read()).await {
            Ok(Ok(observed)) => {
                let matches = observed == plan.desired;
                report.observed = Some(observed);
                report.readback_error = None;
                if matches {
                    report.outcome = if report.request_error.is_some() {
                        Outcome::RequestFailedStateMatches
                    } else {
                        Outcome::Verified
                    };
                    return Ok(report);
                }
            }
            Ok(Err(error)) => {
                report.observed = None;
                report.readback_error = Some(error);
            }
            Err(_) => {
                report.observed = None;
                report.readback_error = Some(Error::new(
                    ErrorKind::General,
                    "mutation readback timed out",
                ));
                break;
            }
        }
        if rejected {
            break;
        }
        let mut pause = if mutation.is_short_lived() {
            FIRST_READBACK_PAUSE
        } else {
            (readback_started.elapsed() / 5).clamp(FIRST_READBACK_PAUSE, LONGEST_READBACK_PAUSE)
        };
        // Start one last read as late as it can still finish before the deadline.
        let before_last_read = deadline
            .saturating_duration_since(Instant::now())
            .saturating_sub(read_started.elapsed() + FIRST_READBACK_PAUSE);
        if !before_last_read.is_zero() {
            pause = pause.min(before_last_read);
        }
        sleep_until((Instant::now() + pause).min(deadline)).await;
    }
    Ok(report)
}

/// The source and destination of a full-object read-modify-write operation.
pub(crate) trait ObjectResource: Sync {
    fn read_object(&self) -> impl Future<Output = Result<Value, Error>> + Send;
    fn put_object(&self, body: &Value) -> impl Future<Output = Result<(), Error>> + Send;
}

type Patch = Box<dyn Fn(&mut Value) -> Result<(), Error> + Send + Sync>;

/// Patch the object as it is at write time, and verify only the state this
/// operation owns. Changes that others made to the rest of the object stay.
pub(crate) struct FullObjectPut<R, S, F> {
    resource: R,
    current: S,
    observe: F,
    patch: Patch,
}

impl<R, S, F> FullObjectPut<R, S, F>
where
    R: ObjectResource,
    S: Clone + PartialEq + Send + Sync,
    F: Fn(&Value) -> Result<S, Error> + Sync,
{
    /// `patch` runs again on the fresh object before the PUT, so a guard that
    /// must hold at write time belongs in it.
    pub(crate) fn prepare(
        resource: R,
        current_body: Value,
        observe: F,
        patch: impl Fn(&mut Value) -> Result<(), Error> + Send + Sync + 'static,
    ) -> Result<(Self, Plan<S>), Error> {
        require_object(&current_body)?;
        let current = observe(&current_body)?;
        let backend = Self {
            resource,
            current: current.clone(),
            observe,
            patch: Box::new(patch),
        };
        let (_, desired) = backend.patched(&current_body)?;
        Ok((backend, Plan { current, desired }))
    }

    fn patched(&self, body: &Value) -> Result<(Value, S), Error> {
        let mut patched = body.clone();
        (self.patch)(&mut patched)?;
        if !patched.is_object() {
            return Err(Error::new(
                ErrorKind::Config,
                "full-object update must preserve a JSON object",
            ));
        }
        let state = (self.observe)(&patched)?;
        Ok((patched, state))
    }
}

fn require_object(body: &Value) -> Result<(), Error> {
    if body.is_object() {
        Ok(())
    } else {
        Err(Error::new(
            ErrorKind::General,
            "portal resource is not a JSON object",
        ))
    }
}

impl<R, S, F> Mutation for FullObjectPut<R, S, F>
where
    R: ObjectResource,
    S: Clone + PartialEq + Send + Sync,
    F: Fn(&Value) -> Result<S, Error> + Sync,
{
    type State = S;

    async fn read(&self) -> Result<S, Error> {
        (self.observe)(&self.resource.read_object().await?)
    }

    async fn write(&self, desired: &S) -> Result<(), Error> {
        let fresh = self.resource.read_object().await?;
        require_object(&fresh)?;
        if (self.observe)(&fresh)? != self.current {
            return Err(Error::new(
                ErrorKind::Usage,
                "the setting changed after the plan was shown; run the command again",
            ));
        }
        let (body, state) = self.patched(&fresh)?;
        if state != *desired {
            return Err(Error::new(
                ErrorKind::Config,
                "desired state does not match the prepared update",
            ));
        }
        if body == fresh {
            return Ok(());
        }
        self.resource.put_object(&body).await
    }
}
