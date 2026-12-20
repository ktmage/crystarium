///|
pub(all) enum NextAction {
  StartInstance
  StopInstance
  WaitForServices
  NoAction
}

///|
pub fn next_action(
  waiting~ : Bool,
  has_activation~ : Bool,
  stopping~ : Bool,
  stop_requested~ : Bool,
  blocked_by_consumers~ : Bool,
  registered~ : Bool,
  failed~ : Bool,
  may_start~ : Bool,
  missing~ : Bool,
) -> NextAction where {
  proof_ensure: result => {
    valid_action(
      result, waiting, has_activation, stopping, stop_requested, blocked_by_consumers,
      registered, failed, may_start, missing,
    )
  },
} {
  if has_activation {
    if stop_requested && !stopping && !blocked_by_consumers {
      StopInstance
    } else {
      NoAction
    }
  } else if registered && !failed && may_start {
    if missing {
      if waiting {
        NoAction
      } else {
        WaitForServices
      }
    } else {
      StartInstance
    }
  } else {
    NoAction
  }
}
