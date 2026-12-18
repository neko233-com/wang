## ADDED Requirements

### Requirement: Ordinary List ergonomic methods

`List<T>` and arrays MUST expose `Add`, `AddRange`, `IsEmpty`, `Last`, `IndexOf`, `CountOf`, `RemoveAt`, `RemoveValue`, `Swap`, `Reverse`, `Fill` and `Truncate` with the same names and meanings on the reference VM and on the native backend.

`Add` MUST be exactly `Push`, and `RemoveAt` MUST be exactly `Remove`. `AddRange(other)` MUST append every element of the argument in order and MUST tolerate `other` being the receiver by capturing the pre-call length first. `Fill(v)` MUST overwrite existing elements and MUST NOT change the length. `Truncate(n)` MUST clear for `n <= 0` and MUST be a no-op when `n` exceeds the current length. `Reverse` MUST NOT reorder anything when the length is 0 or 1.

`IndexOf(v)` MUST return the zero-based index of the first element equal to `v`, or `-1` when no element matches. `CountOf(v)` MUST return the number of matching elements, and `RemoveValue(v)` MUST remove only the first match and report whether it removed one. All three MUST use the same element comparison as `Contains`, so a caller never observes `Contains` and `IndexOf` disagreeing over one list state.

Because the LINQ query surface already owns `Count` and `First`, by-value counting MUST be spelled `CountOf`; `Count` MUST keep accepting only a predicate.

#### Scenario: Appending a list to itself

- **WHEN** a three-element list calls `AddRange` with itself as the argument
- **THEN** the result has six elements, the first three unchanged and the last three equal to them in order

#### Scenario: Value search over an immutable view

- **WHEN** a `ReadOnlyList<int>` view holds `7, 9, 7` and the caller asks `IndexOf(9)` and `CountOf(7)`
- **THEN** the answers are `1` and `2`, and both calls compile because neither mutates
- **AND** `Swap`, `Reverse`, `Fill`, `Truncate`, `AddRange`, `RemoveValue` on the same view are rejected as `mutates a ReadOnlyList`

#### Scenario: Empty and boundary inputs

- **WHEN** `Last`, `RemoveValue` or `Truncate` is called on an empty list, or `Swap` is given an out-of-range index
- **THEN** `Last` and the out-of-range `Swap` report a checked failure, while `RemoveValue` returns `false` and `Truncate(0)` leaves an empty list

#### Scenario: Element equality the native backend cannot honor

- **WHEN** native win64 compiles `IndexOf`, `CountOf` or `RemoveValue` on a list whose element type is a class
- **THEN** the build is rejected before any object is produced, naming the element type
- **AND** the VM remains free to answer with field-value equality, so no program silently returns two different answers depending on the backend

#### Scenario: Numbers, enums and strings

- **WHEN** the element type is an integer, float, enum or `string`
- **THEN** both backends compare by value, strings by their bytes, and every method above returns the same result on each