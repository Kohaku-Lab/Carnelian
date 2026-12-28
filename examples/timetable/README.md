# Timetable

Puts talks into as few rooms as possible, prints the plan of each room, and adds up the minutes by topic.

- `self.talks[-1].end() <= start` asks the last talk of a room; `not self.talks or` comes before it, so an
  empty room is free.
- `by_topic` groups objects in a `dict[str, list[Talk]]`, and `minutes_by_topic` makes a new `dict` from it
  in one expression.
- A `Talk` stands in the list of the caller and in a room. That is fine as long as neither is changed.
