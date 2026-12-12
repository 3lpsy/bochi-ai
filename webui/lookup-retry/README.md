# bochi-ai-webui-lookup-retry

`LookupRetry` is the Retry button under a picker or filter whose options failed to load. The picker's own box already says what failed ("Could not load teams."); this reads the lookup again, so a form never offers an empty list as if nothing existed. Forms, drawers and filter bars that load choices from the gateway show it beside the control.
