### RemoveAccount

A plugin MUST return accepted=true only after completing
local account removal, including deletion of credentials
and account-specific session state.

Removing an already absent account SHOULD be treated as
successful.

A successful removal does not necessarily imply remote
platform session revocation.

The host MUST retain its account registry entry when the
operation outcome is rejected or unknown.