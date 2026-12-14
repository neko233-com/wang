## ADDED Requirements

### Requirement: Validate private Win64 Unit capture width before registration

The isolated Win64 compiler SHALL carry the checked count of two to four Unit captures to native admission without changing the ordinary Task mask. The runtime SHALL reject malformed descriptors before assuming release responsibility and SHALL consume private admission bits before dispatch.

#### Scenario: Zero scalars and a fourth argument survive

- **WHEN** the checked one-site plan includes zero scalars or a fourth nonzero scalar
- **THEN** the observer receives exactly the declared words, one nominal terminal kind and one release callback

#### Scenario: An undeclared slot or missing owner is rejected

- **WHEN** a registration has nonzero unused data, reserved count code 3, a null required owner, an owner outside its width, a foreign marker or extra selector bits
- **THEN** no callback, new worker or registered ticket consumes its captures

#### Scenario: Public selectors stay unchanged

- **WHEN** an ordinary Join is registered without the private Unit marker
- **THEN** it continues to receive its Boolean projection and rejects Unit admission bits
