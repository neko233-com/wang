## ADDED Requirements

### Requirement: Whole text, independent chunks and raw bytes

`Sys.FsReadText` MUST validate the entire file as UTF-8 without stripping BOM or NUL. Invalid text returns an error envelope with false ok, IoError, nonempty message, the input path and null value. Successful `Sys.FsReadByteBuf` and `Sys.FsReadBytes` MUST preserve every byte, as a byte buffer and lowercase hex respectively, independent of text decoding. Existing permissions and path resolution apply.

#### Scenario: One binary file, three successful or failed representations
- **WHEN** reading 00 FF E8 8C B6 F0 9F 8D by the three APIs
- **THEN** only the text read fails; both binary representations retain all eight bytes, even after a failed text read

#### Scenario: Empty and valid files
- **WHEN** an empty file or a file containing EF BB BF 00 is read as text
- **THEN** the successful value is the empty string or U+FEFF followed by U+0000 respectively

### Requirement: Per-read UTF-8 replacement, not streaming reassembly

`Sys.FsReadChunk` MUST decode only the bytes of the current read like Rust `String::from_utf8_lossy`. The 1 to 1048576 clamp counts input bytes, not output bytes or scalars. Only a zero-byte read reports EOF. No partial scalar survives to a later call. The reader and handle APIs retain their existing return shapes and close behavior.

#### Scenario: Read across an otherwise valid scalar
- **WHEN** a reader consumes E8 8C in one read and B6 in the next
- **THEN** each nonempty chunk returns one U+FFFD and EOF false; the next empty read at file end returns empty text and EOF true, and a closed handle reports InvalidPath
