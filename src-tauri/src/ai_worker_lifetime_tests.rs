use super::replace_worker;
use std::sync::{Arc, Mutex};

struct Resource {
    name: &'static str,
    events: Arc<Mutex<Vec<&'static str>>>,
}
impl Drop for Resource {
    fn drop(&mut self) {
        self.events.lock().unwrap().push(self.name);
    }
}

#[test]
fn previous_service_is_destroyed_before_replacement_allocation() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut slot = Some(Resource {
        name: "old released",
        events: events.clone(),
    });
    replace_worker(&mut slot, || {
        assert_eq!(*events.lock().unwrap(), ["old released"]);
        events.lock().unwrap().push("new allocated");
        Ok(Resource {
            name: "new released",
            events: events.clone(),
        })
    })
    .unwrap();
    assert_eq!(slot.as_ref().unwrap().name, "new released");
    drop(slot);
    assert_eq!(
        *events.lock().unwrap(),
        ["old released", "new allocated", "new released"]
    );
}

#[test]
fn cancelled_replacement_releases_old_and_partial_resources_without_reviving_old() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut slot = Some(Resource {
        name: "old released",
        events: events.clone(),
    });
    let (fence, invalidate) = super::test_generation_fence();
    let error = replace_worker(&mut slot, || {
        assert_eq!(*events.lock().unwrap(), ["old released"]);
        let _partial = Resource {
            name: "partial released",
            events: events.clone(),
        };
        invalidate();
        fence.check()?;
        panic!("cancelled replacement must not complete")
    })
    .unwrap_err();
    assert!(error.contains("cancelled"));
    assert!(slot.is_none());
    assert_eq!(
        *events.lock().unwrap(),
        ["old released", "partial released"]
    );
    replace_worker(&mut slot, || {
        Ok(Resource {
            name: "retry released",
            events: events.clone(),
        })
    })
    .unwrap();
    drop(slot);
    assert_eq!(events.lock().unwrap().last(), Some(&"retry released"));
}
