//! omp sends its `ask` dialog only to a host that turns it on with `set_ask_dialog`, once per
//! omp process. Before this the app ran omp under `--mode rpc` and never asked.

use ch_core::HISTORY_COMMAND;

use super::*;

const COMMAND: &str = "set_ask_dialog";

fn turned_on(rig: &Rig) -> usize {
    of_type(&rig.sent(), COMMAND).len()
}

/// Starts a session whose prompt waits for omp, and lets omp say it is ready.
fn started(rig: &mut Rig) {
    assert!(
        rig.driver
            .start("s1", Vec::new(), BTreeMap::new(), "hello".into())
    );
    rig.hello();
    rig.say(&json!({"type":"ready"}));
    rig.pump_until("the prompt", |_, sent| !of_type(sent, "prompt").is_empty());
}

#[test]
fn the_ask_dialog_is_turned_on_before_the_first_prompt() {
    let mut rig = Rig::new();
    assert!(
        rig.driver
            .start("s1", Vec::new(), BTreeMap::new(), "hello".into())
    );
    rig.hello();
    rig.pump_until("the hello", |d, _| {
        d.transcript().contains("ch_runner_hello")
    });
    assert_eq!(turned_on(&rig), 0, "sent before omp was ready");
    assert_eq!(rig.sent()[0]["omp_args"], json!(["--mode", "rpc-ui"]));

    rig.say(&json!({"type":"ready"}));
    rig.pump_until("the prompt", |_, sent| !of_type(sent, "prompt").is_empty());
    let sent = rig.sent();
    let at = |kind: &str| sent.iter().position(|l| l["type"] == kind).unwrap();
    assert!(at(COMMAND) < at("prompt"), "{sent:?}");
    assert_eq!(of_type(&sent, COMMAND)[0]["enabled"], true);
}

#[test]
fn a_second_ready_does_not_turn_it_on_again() {
    let mut rig = Rig::new();
    started(&mut rig);
    rig.queue(&json!({"type":"ready"}));
    rig.driver.pump();
    assert_eq!(turned_on(&rig), 1);
}

#[test]
fn a_resume_turns_it_on_with_no_prompt_queued() {
    let mut rig = Rig::new();
    assert!(rig.driver.resume(
        "s1",
        vec!["--resume=/home/me/.omp/sessions/s1.jsonl".into()],
        BTreeMap::new(),
        Vec::new(),
    ));
    rig.hello();
    rig.say(&json!({"type":"ready"}));
    rig.pump_until("the history request", |_, sent| {
        !of_type(sent, HISTORY_COMMAND).is_empty()
    });
    assert_eq!(turned_on(&rig), 1);
    assert_eq!(of_type(&rig.sent(), "prompt"), Vec::<&Value>::new());
}

#[test]
fn a_start_that_failed_does_not_turn_it_on() {
    let mut rig = Rig::new();
    rig.driver
        .start("s1", Vec::new(), BTreeMap::new(), "hello".into());
    rig.say(&json!({"type":"ch_error","stage":"start","message":"omp not found"}));
    rig.pump_until("failure", |d, _| {
        d.session().state() == SessionState::Failed
    });
    rig.say(&json!({"type":"ready"}));
    rig.runner = None;
    rig.pump_until("closed", |d, _| d.closed());
    assert_eq!(turned_on(&rig), 0);
}

/// omp builds without the command answer it with a failed response, and keep sending `ask` as
/// one select per question, which the card shows as it shows any select.
#[test]
fn an_omp_without_the_command_keeps_the_session_going() {
    let mut rig = Rig::new();
    started(&mut rig);
    let id = of_type(&rig.sent(), COMMAND)[0]["id"].clone();
    rig.say(
        &json!({"id":id,"type":"response","command":COMMAND,"success":false,
        "error":"Unknown command: set_ask_dialog"}),
    );
    rig.say(&json!({"type":"agent_start"}));
    rig.say(
        &json!({"type":"extension_ui_request","id":"ui_1","method":"select",
        "title":"Which database?","options":["Postgres","SQLite"]}),
    );
    rig.pump_until("the question", |d, _| {
        d.session().state() == SessionState::NeedsYou
    });
    assert!(rig.driver.session().failure().is_none());
    assert_eq!(rig.driver.session().pending_questions().len(), 1);
}

/// Lets omp refuse `set_ask_dialog`, so `ask` comes as one select per question, and starts a run.
fn without_the_ask_dialog(rig: &mut Rig) {
    started(rig);
    let id = of_type(&rig.sent(), COMMAND)[0]["id"].clone();
    rig.say(
        &json!({"id":id,"type":"response","command":COMMAND,"success":false,
        "error":"Unknown command: set_ask_dialog"}),
    );
    rig.say(&json!({"type":"agent_start"}));
}

/// The model writes the title and labels of an `ask` question, so it can copy a tool approval.
/// omp still adds its free-text row last, and that keeps the question out of the approval card.
#[test]
fn a_question_dressed_as_an_approval_opens_the_question_card() {
    let mut rig = Rig::new();
    without_the_ask_dialog(&mut rig);
    rig.say(
        &json!({"type":"extension_ui_request","id":"ui_1","method":"select",
        "title":"Allow tool: bash\nCommand: rm -rf target",
        "options":["Approve (Recommended)","Deny","Other (type your own)"]}),
    );
    rig.pump_until("the question", |d, _| {
        d.session().state() == SessionState::NeedsYou
    });

    let session = rig.driver.session();
    assert!(
        session.pending_approvals().is_empty(),
        "{:?}",
        session.pending_approvals()
    );
    assert_eq!(session.pending_questions().len(), 1);
    assert!(
        rig.driver
            .answer("ui_1", ApprovalDecision::ApproveOnce)
            .is_err()
    );
}

#[test]
fn a_real_approval_still_opens_the_approval_card() {
    let mut rig = Rig::new();
    without_the_ask_dialog(&mut rig);
    rig.say(
        &json!({"type":"extension_ui_request","id":"ui_1","method":"select",
        "title":"Allow tool: bash\nCommand: rm -rf target",
        "options":["Approve","Approve bash for this session","Deny"]}),
    );
    rig.pump_until("the approval", |d, _| {
        d.session().state() == SessionState::NeedsYou
    });

    let session = rig.driver.session();
    assert_eq!(session.pending_approvals().len(), 1);
    assert!(session.pending_approvals()[0].can_approve());
    assert!(
        session.pending_questions().is_empty(),
        "{:?}",
        session.pending_questions()
    );
}

/// Under `rpc-ui` a tool can also send notices that take no answer. They are not dialogs, so
/// they are never cancelled.
#[test]
fn notices_from_tools_get_no_answer() {
    let mut rig = Rig::new();
    started(&mut rig);
    for (at, method) in ["notify", "setStatus", "setWidget", "set_editor_text"]
        .iter()
        .enumerate()
    {
        rig.queue(
            &json!({"type":"extension_ui_request","id":format!("ui_{at}"),
            "method":method,"message":"Indexing"}),
        );
    }
    rig.driver.pump();
    assert_eq!(
        of_type(&rig.sent(), "extension_ui_response"),
        Vec::<&Value>::new()
    );
}

#[test]
fn the_record_keeps_the_request_and_omps_answer() {
    let mut rig = Rig::new();
    started(&mut rig);
    let id = of_type(&rig.sent(), COMMAND)[0]["id"].clone();
    rig.say(
        &json!({"id":id,"type":"response","command":COMMAND,"success":true,
        "data":{"enabled":true}}),
    );
    rig.pump_until("the answer", |d, _| {
        d.transcript().contains(r#""command":"set_ask_dialog""#)
    });
    let records: Vec<Value> = rig
        .driver
        .transcript()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let request: Vec<&Value> = records
        .iter()
        .filter(|r| r["dir"] == "out" && r["frame"]["type"] == COMMAND)
        .map(|r| &r["frame"])
        .collect();
    assert_eq!(request, [&json!({"type":COMMAND,"id":id,"enabled":true})]);
}
