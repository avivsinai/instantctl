use clap::Args as ClapArgs;
use instantctl_api::client::replace;

use crate::context::{CommandContext, CommandResult};

#[derive(Debug, ClapArgs)]
pub struct ReadArgs {
    /// Device MAC address or exact unique name.
    pub device: String,
}

pub async fn run(args: ReadArgs, context: &CommandContext) -> anyhow::Result<CommandResult> {
    let site = super::site::read::required_site(context, "device replacement candidates require")?;
    let client = context.client()?;
    let data = replace::candidates(&client, site, &args.device).await?;
    Ok(CommandResult::success(data))
}
