## ADDED Requirements

### Requirement: List aliases and range append

`Add` MUST be exactly `Push`. `RemoveAt` MUST be exactly `Remove`.

`AddRange(other)` MUST append every element of the argument in order, and MUST tolerate `other` being the receiver by capturing the pre-call length before appending.

#### Scenario: Appending a list to itself

- **WHEN** a three-element list calls `AddRange` with itself as the argument
- **THEN** the result has six elements, the first three unchanged and the last three equal to them in order

#### Scenario: Appending an empty list

- **WHEN** `AddRange` is given a list with no elements
- **THEN** the receiver is unchanged and reports the same length as before

### Requirement: List emptiness, last element and tail edits

`IsEmpty()` MUST report whether the length is zero. `Last()` MUST return the final element and MUST report a checked failure on an empty list.

`Fill(v)` MUST overwrite every existing element with `v` and MUST NOT change the length. `Truncate(n)` MUST clear the list for `n <= 0`, MUST be a no-op when `n` is at least the current length, and MUST keep the first `n` elements otherwise.

#### Scenario: Boundary inputs

- **WHEN** `Last` is called on an empty list
- **THEN** the call reports a checked failure instead of reading out of bounds

#### Scenario: Fill and Truncate never grow

- **WHEN** a four-element list calls `Fill(0)` and then `Truncate(9)`
- **THEN** the length stays four and every element is `0`

#### Scenario: Truncating to nothing

- **WHEN** `Truncate(0)` or `Truncate` with a negative count is called
- **THEN** the list becomes empty

### Requirement: List value search

`IndexOf(v)` MUST return the zero-based index of the first element equal to `v`, or `-1` when none matches. `CountOf(v)` MUST return the number of matching elements. `RemoveValue(v)` MUST remove only the first match and report whether it removed one.

#### Scenario: Value search over an immutable view

- **WHEN** a `ReadOnlyList<int>` view holds `7, 9, 7` and the caller asks `IndexOf(9)` and `CountOf(7)`
- **THEN** the answers are `1` and `2`, and both calls compile because neither mutates

#### Scenario: Removing the first match only

- **WHEN** a list holds `1, 1` and calls `RemoveValue(1)`
- **THEN** it returns `true` and the list holds one element

### Requirement: List value search comparison and naming

Value search MUST use the same element comparison as `Contains`, so `Contains` and `IndexOf` never disagree over one list state. By-value counting MUST be spelled `CountOf`, because the query surface already owns `Count(pred)` and `First()`.

#### Scenario: Misses

- **WHEN** `IndexOf`, `CountOf` or `RemoveValue` is asked for a value no element matches
- **THEN** the answers are `-1`, `0` and `false` respectively

### Requirement: List in-place reordering

`Swap(i, j)` MUST exchange the two slots. `Reverse()` MUST reverse the order in place. Neither MUST change the length. `Swap` MUST report a checked failure for an out-of-range index, and `Reverse` MUST leave a list of length 0 or 1 untouched.

#### Scenario: Swap and reverse

- **WHEN** a list holds `1, 2, 3, 4`, calls `Swap(0, 3)` and then `Reverse`
- **THEN** the slots held `4, 2, 3, 1` after the swap and hold `1, 3, 2, 4` after the reverse

### Requirement: List mutators on read-only views and on the native backend

`Swap`, `Reverse`, `Fill`, `Truncate`, `AddRange` and `RemoveValue` MUST be rejected as `mutates a ReadOnlyList` on a read-only view.

Native win64 MUST compile `IndexOf`, `CountOf` and `RemoveValue` for scalar, enum and `string` elements, comparing strings by their bytes. It MUST reject the same three calls when the element type is a class, naming that type, because it compares class instances by identity while the VM compares fields by value.

#### Scenario: Read-only rejection

- **WHEN** `Swap`, `Reverse`, `Fill`, `Truncate`, `AddRange` or `RemoveValue` is called on a `ReadOnlyList`
- **THEN** the program is rejected at check time

#### Scenario: Element equality the native backend cannot honor

- **WHEN** native win64 compiles `IndexOf`, `CountOf` or `RemoveValue` on a list whose element type is a class
- **THEN** the build is rejected before any object is produced, naming the element type
- **AND** the VM remains free to answer with field-value equality, so no program silently returns two different answers depending on the backend

#### Scenario: Numbers, enums and strings agree

- **WHEN** the element type is an integer, float, enum or `string`
- **THEN** both backends compare by value, strings by their bytes, and every method above returns the same result on each