//! A step up out of a link that a text says by no more than an end of its path (#787): behind a folder nobody says, `$DIR/clay/far/../maker`, and from the folder of
//! the library the build goes to work in, `x/../Q4`. The step was taken by the words alone, and the model it leads to was nobody's.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a helper of a test may stop where it found something wrong")]

use crate::app::App;
use crate::models::gc::ModelGc;
use crate::models::gc::tests::{controller, put, topology};
use crate::tests::TestFolder;
use serde_json::{Value, json};
use std::sync::Arc;

/// A controller whose models folder holds `files`, and `links`, each where it stands with its words.
fn library(name: &str, files: &[&str], links: &[(&str, &str)]) -> (TestFolder, Arc<App>) {
    let (folder, app) = controller(name);
    for rel in files {
        put(&app, rel, b"weights");
    }
    for (at, words) in links {
        let at = app.models_dir().join(at);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(words, at).unwrap();
    }
    (folder, app)
}

/// What the build of `config` needs.
fn needed_by(app: &App, mut config: Value) -> Vec<String> {
    config["RUNNER"] = json!("llama-server");
    topology(app, &[("box", 1, config)], json!({}));
    let list = ModelGc::of(app).list_unused();
    let rows = list["files"].as_array().unwrap().iter().filter(|row| row["referenced"] == true);
    let mut needed: Vec<String> = rows.map(|row| row["path"].as_str().unwrap().to_string()).collect();
    needed.sort();
    needed
}

/// What it needs where its own words say this folder.
fn told(app: &App, folder: &str) -> Vec<String> {
    needed_by(app, json!({"EXTRA_ARGS": format!("--dir {folder} --x 1")}))
}

/// Folders nobody says, as a text says them before a path.
const NOWHERE: [&str; 6] = ["$DIR/", "${DIR}/", "../", "$(pwd)/", "/mnt/*/", "/srv/$NAME/shelf-?/"];

/// The step goes above the place the link leads to, as a system takes it, and above the link itself, as a shell's `cd` does. Of links with one end each may be meant,
/// and none of them is the first.
#[test]
fn a_step_up_out_of_a_link_said_by_the_end_of_its_path_is_taken_by_where_it_leads() {
    let (by_link, by_words) = ("elm/maker/a.gguf", "fir/clay/maker/b.gguf");
    let files = [by_link, by_words, "ash/maker/c.gguf", "elm/deep/d.gguf", "birch/maker/e.gguf", "birch/deep/f.gguf"];
    let links = [("oak/clay/far", "../../elm/deep"), ("oak/clay/out", "/home/user/far"), ("oak/clay/ring", "ring")];
    let (_folder, app) = library("steps-by-end", &files, &links);
    for place in NOWHERE {
        assert_eq!(told(&app, &format!("{place}clay/far/../maker")), [by_link, by_words], "{place}");
        for none in ["clay/out/../maker", "clay/ring/../maker"] {
            assert_eq!(
                told(&app, &format!("{place}{none}")),
                [by_words],
                "negative: {place}{none}: it leads to no place of the library"
            );
        }
        for none in ["big-clay/far/../maker", "clay/far-off/../../maker/x", "clay/far/maker"] {
            assert_eq!(
                told(&app, &format!("{place}{none}")),
                Vec::<String>::new(),
                "negative: {place}{none}: no end of its path"
            );
        }
    }
    assert_eq!(
        told(&app, "/srv/clay/far/../maker"),
        Vec::<String>::new(),
        "negative: somebody says the folder before the end, and it is another one"
    );
    std::fs::create_dir_all(app.models_dir().join("ash/clay")).unwrap();
    std::os::unix::fs::symlink("../../birch/deep", app.models_dir().join("ash/clay/far")).unwrap();
    for place in NOWHERE {
        assert_eq!(
            told(&app, &format!("{place}clay/far/../maker")),
            ["birch/maker/e.gguf", by_link, by_words],
            "{place}: another link of that end"
        );
    }
}

/// A step may lead above a folder at the library's top: to a folder there, and to no folder of its name anywhere else. A step more is taken from where the first
/// one led.
#[test]
fn a_step_up_out_of_such_a_link_may_lead_to_the_top_of_the_library_and_be_followed_by_another() {
    let files = ["maker/a.gguf", "elm/maker/b.gguf", "elm/deep/maker/c.gguf", "elm/deep/er/d.gguf", "birch/x.gguf"];
    let links = [("oak/clay/top", "../../birch"), ("oak/clay/far", "../../elm/deep/er")];
    let (_folder, app) = library("steps-to-the-top", &files, &links);
    for place in NOWHERE {
        assert_eq!(told(&app, &format!("{place}clay/top/../maker")), ["maker/a.gguf"], "{place}");
        // Behind a step up a folder of one name may be the one at the top as well: any folder may be a link nobody here knows (#768).
        assert_eq!(told(&app, &format!("{place}clay/far/../maker")), ["elm/deep/maker/c.gguf", "maker/a.gguf"], "{place}");
        assert_eq!(told(&app, &format!("{place}oak/clay/far/../../maker")), ["elm/maker/b.gguf", "maker/a.gguf"], "{place}");
    }
}

/// A build goes to work in a folder of the library, and says its model from there: `x/../Q4`, `./x/../Q4`. The link stands in that folder. Where it works is told by
/// the field for it or by a `cd`, and its folder by any end of its path that is said.
#[test]
fn a_step_up_out_of_a_link_of_the_working_folder_is_taken_by_where_it_leads() {
    // The folder it works in is the build's with all in it, and so is what a link there leads to.
    let (model, deep, own) = ("elm/more/Q4/a.gguf", "elm/more/deep/b.gguf", "oak/clay/near.gguf");
    let files = [model, deep, own, "fir/more/Q4/c.gguf", "elm/more/Q8/d.gguf"];
    let (_folder, app) = library("steps-of-work", &files, &[("oak/clay/x", "../../elm/more/deep")]);
    let works = |place: &str, path: &str| {
        [
            json!({"WORKDIR": place, "EXTRA_ARGS": format!("--dir {path} --x 1")}),
            json!({"COMMAND": format!("cd {place} && serve --dir {path}")}),
            json!({"COMMAND": format!("cd {place}; serve --dir={path} --x 1")}),
        ]
    };
    let paths = ["x/../Q4", "./x/../Q4", "x/./../Q4/"];
    for place in ["/mnt/models/oak/clay", "~/models/oak/clay/", "$SHELF/oak/clay", "oak/clay"] {
        for config in paths.into_iter().flat_map(|path| works(place, path)) {
            assert_eq!(needed_by(&app, config.clone()), [model, deep, own], "{config}");
        }
    }
    // Behind a folder nobody says a mark may be of a name, `clay && serve --dir x` (#768), and the step leads to any folder of that name as well.
    for config in
        ["$SHELF/clay", "/srv/*/clay"].into_iter().flat_map(|place| paths.into_iter().flat_map(move |path| works(place, path)))
    {
        assert!(needed_by(&app, config.clone()).contains(&model.to_string()), "{config}");
    }
    // The folder it works in is another one, or nobody says it is of the library. By the words the step leads to a folder that is not there.
    for place in ["/mnt/models/fir", "/mnt/models/oak/big-clay", "/home/user", "/mnt/clay/oak"] {
        for config in works(place, "x/../Q4") {
            assert!(!needed_by(&app, config.clone()).contains(&model.to_string()), "negative: {config}");
        }
    }
    for none in ["x/Q4", "y/../Q4", "clay/x/../Q4", "x/../Q5"] {
        for config in works("/mnt/models/oak/clay", none) {
            assert_eq!(needed_by(&app, config.clone()), [deep, own], "negative: {config}");
        }
    }
    assert_eq!(needed_by(&app, json!({"COMMAND": "serve --dir x/../Q4"})), Vec::<String>::new(), "negative: it goes nowhere");
}

/// A folder of the library may stand where a library elsewhere has a link, and another link in that folder: the step out of the second one leads above the folder
/// too, and not only above the place the first leads to.
#[test]
fn a_step_up_is_taken_in_a_folder_that_another_place_has_a_link_at() {
    let model = "oak/far/maker/a.gguf";
    let links = [("oak/far/x", "../../oak/far/deep"), ("oak/far/deep/none", "nothing")];
    let (folder, app) = library("steps-both", &[model, "elm/far/maker/b.gguf"], &links);
    let away = folder.path.join("lib-a");
    std::fs::create_dir_all(away.join("elm")).unwrap();
    std::fs::write(away.join(crate::models::store_probe::MARKER_NAME), json!({"id": "lib-a", "name": "lib-a"}).to_string())
        .unwrap();
    std::os::unix::fs::symlink("elm", away.join("oak")).unwrap();
    let stores = json!([{"id": "lib-a", "name": "lib-a", "path": away.to_string_lossy()}]);
    app.admin.saving(|doc| doc.insert("modelStores".to_string(), stores));
    let of = |path: &str| told(&app, &format!("{path}/../maker"));
    assert_eq!(of("/mnt/models/oak/far/x"), [model], "no look at the library yet");
    crate::models::stores::StoreRegistry::of(&app).statuses(true);
    for place in ["/mnt/models/", "$DIR/"] {
        assert_eq!(
            of(&format!("{place}oak/far/x")),
            ["elm/far/maker/b.gguf", model],
            "{place}: by the folder, and by the link at its place"
        );
    }
}

/// A text of many steps beside hundreds of links of one end would fill the memory, a copy of the text for each. Past the room there is for them the build needs every
/// file, as with a text that is not read; a few of either cost nothing.
#[test]
fn a_text_with_more_ways_than_there_is_room_for_names_every_file() {
    let names: Vec<(String, String)> =
        (0..300).map(|number| (format!("n{number}/clay/far"), format!("../../deep{number}/er"))).collect();
    let links: Vec<(&str, &str)> = names.iter().map(|(at, words)| (at.as_str(), words.as_str())).collect();
    let files = ["birch/a.gguf", "deep7/maker/b.gguf"];
    let (_folder, app) = library("steps-room", &files, &links);
    assert_eq!(told(&app, "$DIR/clay/far/../maker"), ["deep7/maker/b.gguf"]);
    let many = "clay/far/../".repeat(120);
    assert_eq!(told(&app, &format!("$DIR/{many}maker")), files, "so many copies of so long a text are not made");
    assert_eq!(
        told(&app, &format!("$DIR/{many}none").replace("far", "fir")),
        Vec::<String>::new(),
        "negative: the same steps, out of no link"
    );
}
