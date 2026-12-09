//! The publish-renew-store loop under paused time: each identity reaches the reporter before its
//! save, and a save that never completes stops neither the publication nor the next renewal.

use std::{cell::RefCell, time::Duration};

use tokio::{sync::watch, time::Instant};

use super::{FIRST_RETRY, Identity, keep_current};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// An identity that its key names; its certificate does not parse, so its renewal is due at the floor.
fn numbered(number: u8) -> Identity {
    Identity {
        key_der: vec![number],
        certificate_der: Vec::new(),
        ca_der: Vec::new(),
        token_sha256: None,
    }
}

fn number(identity: &Identity) -> u8 {
    identity.key_der[0]
}

#[tokio::test(start_paused = true)]
async fn a_renewed_identity_is_published_while_its_save_never_completes() -> TestResult {
    let (sender, mut receiver) = watch::channel(None);
    let renew = |identity: Identity| async move { Some(numbered(number(&identity) + 1)) };
    let never = |_: Identity| std::future::pending::<()>();
    let started = Instant::now();
    let published = async {
        let mut published = Vec::new();
        for _ in 0..3 {
            receiver.changed().await?;
            let current = receiver.borrow_and_update().as_ref().map(number);
            published.push((current, started.elapsed()));
        }
        Ok::<_, watch::error::RecvError>(published)
    };
    let published = tokio::select! {
        () = keep_current(numbered(1), false, &sender, renew, never) => {
            return Err("the loop ended".into());
        }
        published = published => published?,
        // Paused time runs on to this timer when nothing else can go on.
        () = tokio::time::sleep(FIRST_RETRY * 10) => return Err("not published in time".into()),
    };
    assert_eq!(
        published,
        [
            (Some(1), Duration::ZERO),
            (Some(2), FIRST_RETRY),
            (Some(3), FIRST_RETRY * 2),
        ],
        "the enrolled identity at once, then each renewal when it is due"
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn each_new_identity_is_saved_after_it_is_published_and_a_stored_one_is_not_saved_again() {
    let (sender, receiver) = watch::channel(None);
    let published = || receiver.borrow().as_ref().map(number);
    // Each save, with the identity that the reporter had at that moment.
    let saves = RefCell::new(Vec::new());
    let save = |identity: Identity| {
        saves.borrow_mut().push((number(&identity), published()));
        std::future::ready(())
    };
    let renew = |identity: Identity| {
        let next = number(&identity) + 1;
        std::future::ready((next <= 3).then(|| numbered(next)))
    };

    keep_current(numbered(1), true, &sender, renew, save).await;
    assert_eq!(saves.take(), [(2, Some(2)), (3, Some(3))]);
    assert_eq!(published(), Some(3), "a refused renewal keeps the last one");

    // An identity from an enrolment is new: it is saved too, after it is published.
    let refused = |_: Identity| std::future::ready(None);
    keep_current(numbered(7), false, &sender, refused, save).await;
    assert_eq!(saves.take(), [(7, Some(7))]);
}
