---
name: session-tool-denied
description: Message sent within the same turn when an Antigravity session ends its answer at a tool call that was not allowed.
---
# Tool call not allowed

agy ends the turn as soon as a tool call is denied, without giving the model a turn to speak. This message gives it one.

## message
[Tool call not allowed] The tool call you just made was not allowed, so it did not run. In one short sentence, say what was not done because of that. Then go on with whatever is left of the request that does not need it. Do not make the same call again, and do not look for another way to get the same thing done. Write in {{language}}.
