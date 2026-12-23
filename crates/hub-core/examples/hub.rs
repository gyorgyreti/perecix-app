//! The core from a command line, for the trial installs of the CI:
//!   hub status | install <id> | uninstall <id> | launch <id>

use hub_core::*;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let catalog = Catalog::builtin();
    let http = client();
    if args.first().is_none_or(|a| a == "status") {
        for a in &catalog.apps {
            let why = a.unavailable(std::env::consts::OS, std::env::consts::ARCH);
            let newest = if why.is_none() { latest(&http, a).await.map(|r| r.version) } else { Err(Error::Unavailable) };
            println!("{} unavailable={why:?} installed={:?} latest={newest:?}", a.id, installed(a));
        }
        return;
    }
    let app = catalog.get(&args[1]).expect("unknown app");
    let done = match args[0].as_str() {
        "install" => match latest(&http, app).await {
            Ok(r) => {
                let t = target(std::env::consts::OS, std::env::consts::ARCH).expect("unknown system");
                match download(&http, app, &r, &t, |_, _| {}).await {
                    Ok(data) => install(app, &r, &data),
                    Err(e) => Err(e),
                }
            }
            Err(e) => Err(e),
        },
        "uninstall" => uninstall(app),
        "launch" => launch(app),
        other => panic!("unknown command: {other}"),
    };
    if let Err(e) = done {
        eprintln!("error: {e:?}");
        std::process::exit(1);
    }
    println!("{} ok, installed={:?}", args[0], installed(app));
}
