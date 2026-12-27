///|
pub using @async_core {
  type TaskGroup,
  type Task,
  type Mutex,
  type CondVar,
  type Future,
  type Promise,
  type Stream,
  type Sink,
  type Semaphore,
}

///|
pub using @async_core {
  with_task_group,
  handle_cancellation,
  protect_from_cancel,
  is_being_cancelled,
}
