## Unreleased

- `venue` v0.4.0, `ledger` a16aa4f.
- Stops and trails. `Own` keeps a held stop as a working order. An amend
  with a price moves a stop's trigger and leaves a trail as it is.
  `OrderEvent::Triggered` turns `Mine.kind` into the limit or market order
  the stop runs as. The text of a command and an event gains the new kinds:
  `stop 95 then within 0.5`, `trail 5 % step 0 then within 0.5`,
  `triggered c9 at 95`.

## Release v0.1.0

- Initial release: `Strategy::step(ctx, input, out)`, `Input` (`Start`,
  `Venue`, `Timer`, `Refused`, `Halted`, `Reset`), `Action` (`Command`,
  `Timer`, `CancelTimer`, `Halt`), `Ctx` and `Coids`, `Own` with
  `submit`, `amend`, `cancel`, `cancel_all`, `adopt` and `apply` over
  `State` (`Sent`, `Working`, `Amending`, `Canceling`, `Unknown`) with
  `Change` and `End`, and `Script` with a text form of inputs and
  actions.
