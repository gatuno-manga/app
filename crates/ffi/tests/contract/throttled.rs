//! The limits of the api (#944): more calls at once than it takes, which the client waits out.

use std::sync::Arc;

use gatuno_http::{Http, HttpError};
use tokio::task::JoinSet;

use crate::app::{App, run};

/// A guest may send three requests to a route in a second.
const CALLS: usize = 8;

async fn tags(http: Arc<Http>) -> Result<(), HttpError> {
    http.get("/tags").send().await.map(drop)
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn calls_over_the_limit_wait_and_are_answered() {
    run(async {
        let app = App::on("contract-hurry");
        let calls: JoinSet<_> = (0..CALLS).map(|_| tags(Arc::clone(&app.http))).collect();
        let answers = calls.join_all().await;
        assert_eq!(answers, [const { Ok(()) }; CALLS]);
    });
}
