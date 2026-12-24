//! The window reaches only the saved text build, through its own scout.
use super::super::*;
use crate::domain::engine_ids::EngineIds;
use crate::fleet::reports::FleetReads;
use crate::models::model_list::ModelList;
use crate::tests::{TestApp, TestFolder};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

#[test]
fn own_line_text_chat_uses_the_running_cell_and_requires_its_model_job() {
    let folder = TestFolder::new("own-line-chat");
    let app = TestApp::over(&folder.path, &[]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let agent = format!("http://{}", listener.local_addr().unwrap());
    let cell = "c3f9a02b1";
    let model = "Example/vendor/UD-IQ4_XS/model-00001-of-00002.gguf";
    let embed = "Embedding/a/Q8/model.gguf";
    for file in [model, "Example/vendor/UD-IQ4_XS/model-00002-of-00002.gguf", embed] {
        let path = app.models_dir().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"GGUF").unwrap();
    }
    let rows = ModelList::of(&app).rows();
    assert!(rows.iter().any(|row| row["path"] == model && row["capability"] == "text"), "{rows:?}");
    let id = app.admin.saving(|doc| {
        EngineIds::put(
            doc,
            &app.runners,
            &json!({"engine":"example-server","version":{"kind":"exact","value":"v1"},
            "launch":{"command":"{home}/run --port {port} --model {model}","health":"/health"}}),
        )
        .unwrap()["engineId"]["number"]
            .clone()
    });
    let keep = |file: &str, running: bool, number: &Value| {
        app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            topology
                .put_slot(cell, json!({"hostId":"box","engineId":number,"config":{"RUNNER":"example-server","MODEL_FILE":file}}));
            topology
                .hosts()
                .insert("box".to_string(), json!({"id":"box","agentUrl":if running {agent.clone()} else {String::new()},"llamaNodes":[{"id":cell,"running":running}]}));
        })
    };
    let talk = CellTalk::with_timeout(&app, 2);
    let body = json!({"cellId":cell,"mode":"text-chat","text":"test"});
    keep(model, false, &id);
    assert!(talk.talk(body.clone()).unwrap_err().status < 500);
    let board = crate::topology::server::TopologyServer::of(&app).state();
    assert_eq!(board["llamaServers"][0]["ownLine"]["tryTextChat"], true, "{board}");
    keep(model, true, &Value::Null);
    assert!(talk.talk(body.clone()).unwrap_err().status < 500);
    for file in [embed, "missing.gguf"] {
        keep(file, true, &id);
        assert!(talk.talk(body.clone()).unwrap_err().status < 500);
    }
    keep(model, true, &id);
    assert!(talk.talk(json!({"cellId":cell,"mode":"spoken-chat","text":"test"})).unwrap_err().status < 500);
    let scout = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let mut reader = BufReader::new(&socket);
        let mut headers = String::new();
        while !headers.ends_with("\r\n\r\n") {
            assert!(reader.read_line(&mut headers).unwrap() > 0);
        }
        let size =
            headers.lines().find_map(|line| line.to_lowercase().strip_prefix("content-length:")?.trim().parse().ok()).unwrap();
        let mut bytes = vec![0; size];
        reader.read_exact(&mut bytes).unwrap();
        let reply = r#"{"choices":[{"message":{"role":"assistant","content":"answer"}}]}"#;
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        )
        .unwrap();
        (headers, serde_json::from_slice::<Value>(&bytes).unwrap())
    });
    let answer = talk.talk(body).unwrap();
    let (headers, request) = scout.join().unwrap();
    assert!(headers.starts_with("POST /api/cell/c3f9a02b1/v1/chat/completions HTTP/1.1\r\n"), "{headers}");
    assert_eq!(request["messages"], json!([{"role":"user","content":"test"}]));
    assert_eq!(answer["text"], "answer");
}

/// #760: a build put on an engine ID of no line of its own while it runs on one: its process still takes the text its page tries, until it is
/// started again.
#[test]
fn a_run_is_talked_to_as_the_line_it_began_on_says() {
    let folder = TestFolder::new("own-line-chat-moved");
    let app = TestApp::over(&folder.path, &[]);
    let (cell, model) = ("c3f9a02b1", "Example/vendor/Q4/model.gguf");
    let path = app.models_dir().join(model);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"GGUF").unwrap();
    ModelList::of(&app).rows();
    let row = |number: &str, version: &str, place: i64| json!({"number": number, "name": null, "engine": "example-server", "version": {"kind": "exact", "value": version}, "place": place});
    app.admin.saving(|doc| {
        let mut lined = row("E1", "v1", 1);
        lined["launch"] = json!({"command": "{home}/run --port {port} --model {model}", "health": "/health"});
        doc.insert("engineIds".to_string(), json!({"next": 3, "ids": [lined, row("E2", "v2", 2)]}));
        let config = json!({"RUNNER": "example-server", "MODEL_FILE": model});
        Topology::of(doc).put_slot(cell, json!({"hostId": "box", "engineId": "E1", "config": config}));
    });
    let heard = |pid: i64| {
        let host = json!({"id": "box", "name": "Box", "agentUrl": "http://127.0.0.1:9"});
        let run = json!({"id": cell, "running": true, "phase": "running", "pid": pid});
        FleetReads::of(&app)
            .record(&json!({"host": host, "agentUrl": "http://127.0.0.1:9", "llamaNodes": [run]}), false)
            .unwrap();
    };
    let tried = || CellTalk::of(&app).cell_node(cell).unwrap().2;
    heard(41);
    assert!(tried(), "its line starts an engine the program does not know, on a model of text");
    app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot(cell).unwrap(), "engineId", json!("E2")));
    assert!(tried(), "the process is the line's still");
    heard(42);
    assert!(!tried(), "negative: started again, on an engine ID that says no line to try");
}
