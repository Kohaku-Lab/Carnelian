# Word count

Counts the words of a text and prints the most common ones with their share.

- `counts.get(word, 0) + 1` counts, and a `dict` keeps its keys in the order in which they came.
- `most_common` sorts twice. Words that are equal in the second sort stay as they were, so they are in the
  order of the alphabet.
- `limit` and `ignored` have defaults. A caller in Carnelian can leave them out; one in Rust gives them all.
