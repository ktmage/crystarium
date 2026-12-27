///|
pub struct Loader {
  priv scope : @crystarium.Scope
  priv records : Map[String, Record]
  priv mutex : @runtime_async.Mutex
  priv mut committed : Array[Entry]
  priv mut dirty : Bool
  priv mut closed : Bool
  priv modules : Map[(String, String), @crystarium.Plugin[Json]]
}

///|
pub fn Loader::new(scope : @crystarium.Scope) -> Loader {
  {
    scope,
    records: Map([]),
    mutex: @runtime_async.Mutex::Mutex(),
    committed: [],
    dirty: false,
    closed: false,
    modules: Map([]),
  }
}

///|
pub fn Loader::snapshots(self : Loader) -> Array[EntrySnapshot] {
  let ids = self.records.keys().collect()
  ids.sort()
  ids.map(fn(id) {
    let record = self.records[id]
    {
      id,
      enabled: record.entry.enabled,
      instance: record.handle.map(handle => handle.snapshot()),
    }
  })
}

///|
pub async fn Loader::reconcile(self : Loader, entries : Array[Entry]) -> Unit {
  let entries = entries.copy()
  self.mutex.acquire()
  defer self.mutex.release()
  guard !self.closed else { raise Closed }
  self.validate(entries)
  @runtime_async.protect_from_cancel(() => self.commit(entries))
}

///|
fn Loader::validate(_self : Loader, entries : Array[Entry]) -> Unit raise {
  let ids : Map[String, Unit] = Map([])
  for entry in entries {
    guard !entry.id.is_empty() && !ids.contains(entry.id) else {
      raise InvalidEntry(entry.id)
    }
    ids[entry.id] = ()
    entry.plugin.validate(entry.config)
  }
}

///|
async fn Loader::commit(self : Loader, entries : Array[Entry]) -> Unit {
  if self.dirty {
    self.apply(self.committed) catch {
      cause => raise RecoveryFailed(cause)
    }
    self.dirty = false
  }
  self.dirty = true
  self.apply(entries) catch {
    cause => {
      let rollback = try {
        self.apply(self.committed)
        self.dirty = false
        None
      } catch {
        error => Some(error)
      }
      raise ReconcileFailed(cause, rollback)
    }
  }
  self.committed = entries
  self.dirty = false
}

///|
async fn Record::await_operation(
  self : Record,
  operation : @crystarium.Operation,
) -> Unit {
  let result = operation.wait()
  // The failing cleanup may belong to a consumer outside this loader.
  self.stalled = result is @crystarium.OperationResult::Failed(_, failures) &&
    failures.any(failure => failure.phase == @crystarium.Phase::Stop)
  guard result is @crystarium.OperationResult::Succeeded(_) else {
    raise ApplyFailed(self.entry.id, result)
  }
}

///|
async fn Record::resume_stop(self : Record) -> Unit {
  guard self.handle is Some(handle) else { return }
  if self.stalled ||
    handle.snapshot().failures.any(fn(failure) {
      failure.phase == @crystarium.Phase::Stop
    }) {
    self.await_operation(handle.retry_stop())
  }
}

///|
async fn Loader::apply(self : Loader, entries : Array[Entry]) -> Unit {
  let desired : Map[String, Entry] = Map::from_iter(
    entries.iter().map(entry => (entry.id, entry)),
  )
  let previous_ids = self.records.keys().collect()
  previous_ids.sort()
  // Resuming one change can remove another handle, even one already visited.
  for id in previous_ids {
    self.records[id].resume_stop()
  }
  for id in previous_ids {
    let record = self.records[id]
    if record.handle is Some(handle) &&
      handle.snapshot().state == @crystarium.State::Removed {
      record.handle = None
    }
    if desired.get(id) is None ||
      desired.get(id) is Some({ enabled: false, .. }) {
      if record.handle is Some(handle) {
        record.await_operation(handle.remove())
        record.handle = None
      }
      if desired.get(id) is None {
        self.records.remove(id)
      }
    }
  }
  for entry in entries {
    let record = self.records.get_or_default(entry.id, {
      entry,
      handle: None,
      stalled: false,
    })
    self.records[entry.id] = record
    if !entry.enabled {
      record.entry = entry
      continue
    }
    match record.handle {
      None => {
        let (handle, operation) = self.scope.install(entry.plugin, entry.config)
        record.entry = entry
        record.handle = Some(handle)
        record.await_operation(operation)
      }
      Some(handle) =>
        if !record.entry.equivalent(entry) {
          let operation = handle.replace(entry.plugin, entry.config)
          record.entry = entry
          record.await_operation(operation)
        }
    }
  }
  // A previously working consumer may have rejected a new provider. Restore
  // changed declarations before retrying it, regardless of declaration order.
  for entry in entries {
    let record = self.records[entry.id]
    if record.handle is Some(handle) &&
      handle.snapshot().state == @crystarium.State::Failed {
      record.await_operation(handle.replace(entry.plugin, entry.config))
    }
  }
}

///|
pub async fn Loader::close(self : Loader) -> Unit {
  self.mutex.acquire()
  defer self.mutex.release()
  if self.closed {
    return
  }
  @runtime_async.protect_from_cancel(() => self.commit([]))
  self.modules.clear()
  self.closed = true
}
