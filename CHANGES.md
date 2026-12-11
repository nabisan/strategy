## Unreleased

- `venue` v0.3.1, `ledger` a7e9cec.

## Release v0.1.0

- Initial release: `Strategy::step(ctx, input, out)`, `Input` (`Start`,
  `Venue`, `Timer`, `Refused`, `Halted`, `Reset`), `Action` (`Command`,
  `Timer`, `CancelTimer`, `Halt`), `Ctx` and `Coids`, `Own` with
  `submit`, `amend`, `cancel`, `cancel_all`, `adopt` and `apply` over
  `State` (`Sent`, `Working`, `Amending`, `Canceling`, `Unknown`) with
  `Change` and `End`, and `Script` with a text form of inputs and
  actions.
