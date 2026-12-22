use lmix_netsource::servers::{self, Change};
use lmix_netsource::Protocol;
use std::error::Error;

/// Show or set the discovery servers of this user
///
/// NDI and OMT programs started from then on use them.
#[derive(clap::Args)]
pub struct Args {
    /// NDI servers as host or host:port, comma separated; "" for none
    #[arg(long, value_delimiter = ',')]
    ndi: Option<Vec<String>>,

    /// OMT server as host:port; "" for none
    #[arg(long)]
    omt: Option<String>,
}

pub fn run(args: &Args) -> Result<(), Box<dyn Error>> {
    let wanted = [
        (Protocol::Ndi, args.ndi.clone()),
        (Protocol::Omt, args.omt.clone().map(|server| vec![server])),
    ];
    // Both are checked before one is written.
    let mut changes = Vec::new();
    for (protocol, servers) in wanted {
        let Some(mut servers) = servers else {
            continue;
        };
        servers.retain(|server| !server.is_empty());
        changes.push(Change::new(protocol, &servers)?);
    }
    for change in changes {
        change.write()?;
    }

    for protocol in Protocol::ALL {
        let servers = servers::get(protocol)?;
        let text = match servers.as_slice() {
            [] => "none (mDNS only)".to_owned(),
            servers => servers.join(", "),
        };
        println!("{protocol}  {text}");
    }
    Ok(())
}
