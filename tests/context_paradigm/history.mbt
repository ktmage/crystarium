///|
/// One completed run. Each step stores the undo it actually obtained, not
/// a function for generating a new undo when cleanup begins.
pub(all) enum History[S] {
  Empty
  Step(History[S], (S) -> S, (S) -> S)
}

///|
/// Positions count from the newest step in the remaining history.
pub(all) enum Position {
  Latest
  Earlier(Position)
}

///|
/// Pick any remaining step, or finish in reverse order. Repeated picks can
/// express every permutation without selecting the same step twice.
pub(all) enum Order {
  Finish
  Pick(Position, Order)
}
