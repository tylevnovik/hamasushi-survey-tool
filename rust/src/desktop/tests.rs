use super::{Event, Job};
use std::{thread, time::Duration};
use tiny_http::{Method, Response, Server};

#[test]
fn survey_worker_reports_server_progress_and_final_code() {
    let server = Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}/start", server.server_addr());
    let fixture = thread::spawn(move || {
        let next = || {
            server
                .recv_timeout(Duration::from_secs(5))
                .unwrap()
                .unwrap()
        };
        let get = next();
        assert_eq!(get.method(), &Method::Get);
        get.respond(Response::from_string(
            r#"<body><div class="progress_bar">50%</div>
            <form name="form1" action="/finish"><label>Test
            <input type="radio" name="q_demo" value="1"></label></form></body>"#,
        ))
        .unwrap();
        let mut post = next();
        assert_eq!(post.method(), &Method::Post);
        assert_eq!(post.url(), "/finish");
        let mut body = String::new();
        post.as_reader().read_to_string(&mut body).unwrap();
        assert!(body.contains("q_demo=1"));
        post.respond(Response::from_string(
            r#"<body><div class="progress_bar">100%</div>验证码：DEMO-123</body>"#,
        ))
        .unwrap();
    });
    let (tx, rx) = async_channel::unbounded();
    let event = Job::Survey(url).run(&tx).unwrap();
    fixture.join().unwrap();
    assert!(matches!(rx.try_recv(), Ok(Event::Page(1, p)) if p == "50%"));
    assert!(matches!(rx.try_recv(), Ok(Event::Page(2, p)) if p == "100%"));
    let Event::Finished(result) = event else {
        panic!("Missing result")
    };
    assert!(result.success);
    assert_eq!(result.code.as_deref(), Some("DEMO-123"));
}
