//! The core from a command line, for the trial installs of the CI:
//!   hub status | list [file] | install <id> | uninstall <id> | launch <id>

use hub_core::*;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let catalog = Catalog::builtin();
    let http = client();
    let t = target(std::env::consts::OS, std::env::consts::ARCH).expect("unknown system");
    if args.first().is_none_or(|a| a == "status") {
        for a in &catalog.apps {
            let why = a.unavailable(std::env::consts::OS, std::env::consts::ARCH);
            let newest = if why.is_none() { latest(&http, a, &t).await.map(|r| r.version) } else { Err(Error::Unavailable) };
            println!("{} unavailable={why:?} installed={:?} latest={newest:?}", a.id, installed(a));
        }
        return;
    }
    if args[0] == "list" {
        let names = |c: &Catalog| c.apps.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        if let Some(file) = args.get(1) {
            // A list about to be published: the apps accept it, and nothing in it is left out.
            let c = Catalog::signed(&std::fs::read(file).expect("no such file")).expect("the list is refused");
            println!("list {}: {:?}", c.serial, names(&c));
            assert_eq!((c.serial, names(&c)), (catalog.serial, names(&catalog)));
            return;
        }
        match catalog.newer(&http).await {
            Ok(Some((c, _))) => println!("newer list {}: {:?}", c.serial, names(&c)),
            Ok(None) => println!("the published list is not newer than the built-in {}", catalog.serial),
            Err(e) => println!("no list: {e:?}"),
        }
        return;
    }
    let app = catalog.get(&args[1]).expect("unknown app");
    let done = match args[0].as_str() {
        "install" => match latest(&http, app, &t).await {
            Ok(r) => {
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
