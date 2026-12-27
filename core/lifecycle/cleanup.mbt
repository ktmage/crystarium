///|
#derive(Debug)
pub(all) suberror CleanupFailed {
  CleanupFailed(@identity.RegistrationId, Error)
}

///|
pub extend CleanupFailed with Debug::{to_repr}

///|
async fn EffectScope::join_tasks(self : EffectScope) -> Unit {
  self.tasks.join()
  // An individual disposal can finish and detach a child while we wait.
  for entry in self.cleanups.copy() {
    if entry.child is Some(child) {
      child.join_tasks()
    }
  }
}

///|
pub async fn EffectScope::cleanup(self : EffectScope) -> Unit {
  guard !self.cleaning else { raise CleanupInProgress }
  self.cleaning = true
  defer {
    self.cleaning = false
  }
  self.request_stop()
  @runtime_async.protect_from_cancel(() => {
    self.join_tasks()
    while self.cleanups.last() is Some(entry) {
      entry.dispose()
      self.cleanups.retain(fn(candidate) { candidate.id != entry.id })
    }
  })
}
