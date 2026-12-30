# Finding problems without a list of what changed

Read this when you are given only an address or an app and asked to find what is wrong with it. There is no spec and no PR, so nothing decides in advance what to check. The mode is simple QA, with its three verdicts.

## Before you start

- Go in with the address alone when it is enough. Ask only for what blocks you: a login, or permission for an action that cannot be undone.
- Agree on nothing about scope if the user gave none. Take the core flows first (create, edit, delete, pay, search), then the screens around them.
- Do not read the source of the app you are testing. A problem read from code has not been seen by anyone, and knowing the code steers you around the paths a user would take.

## Go through it

Follow the main navigation once to see what sections exist, then take them one at a time.

- Finish whole flows the way a person would, with realistic values. A button that works alone often fails at the third step of a flow.
- On each screen try the empty form, a wrong value, a very long value, a double tap, back, and refresh. See what is left after the refresh.
- Look at the empty, loading and failed states, and at what someone without a login or with another role sees.
- Open the console and the network list on every screen. A failed request that the screen hides is found only there.
- Look at one phone width as well as the wide one.

## Write each problem when you find it

Stop and write it down before going on, so that an interrupted session keeps what it found.

1. Make it happen once more. If it does not come back, it is not `문제 있음`: record it as an observation with what you did and how often it appeared.
2. Match the evidence to the problem. Something visible on load (a typo, clipped text, an error at load) needs one capture. Something that takes actions needs a capture for each step, and a video when timing matters.
3. Write the steps so that each one points at its capture.
4. Say what it does to the user, in one of four sizes, and put larger ones first: blocks a core flow or loses data; a main feature does not work and there is no way around; it works but with trouble, or there is a way around; appearance only.

A preference ("this could be prettier") is not a problem. Without a spec, `문제 있음` needs one of these: it does not do what its own label or message says, it loses or shows wrong data, it raises an error, or it leaves the user with no way on.

## When to stop

Stop when the core flows are done and new screens bring only repeats of what you have, or at about ten problems with full evidence. Five that someone can reproduce are worth more than twenty that nobody can. In the report, list the screens you did not reach.
