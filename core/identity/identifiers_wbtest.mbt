///|
test "the last identifier is usable exactly once before exhaustion" {
  assert_eq(successor(9223372036854775806L), Some(9223372036854775807L))
  assert_eq(successor(9223372036854775807L), None)
}
