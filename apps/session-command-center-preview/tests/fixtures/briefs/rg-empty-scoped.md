# Drop the retired --beta-config flag (R1)

Remove the `--beta-config` option from the CLI.

Acceptance:
- `rg -n -- '--beta-config' src plugins docs` prints nothing; tests may still name the flag.
- Add a test `beta_config_flag_is_refused` that passes `--beta-config` and asserts the CLI exits 2.
