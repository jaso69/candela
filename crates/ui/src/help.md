# First steps

## From the fixtures to the first scene

1. In **Patch**, “Add fixture…”: which fixtures they are, how many, and the address set in their menu.
2. In **Outputs**, where the signal goes: a node on the network or a USB cable. It is added switched off; check it and switch it on.
3. In **Program**, select fixtures, give them light and color, and “Save new scene…”. It is kept in the **Library**.
4. In **Live**, each scene is a button.
5. **Control+S** saves the show.

You can also program everything with no outputs: the plan shows how it would look.

## Saving

**Control+S** saves the show, and **Control+Shift+S** saves it under another name. The orange dot on “Shows” warns that there are unsaved changes.

If Candela is closed or the power goes out before saving, nothing is lost: when you open it again the changes are still there, still unsaved, and the scenes that were on come back in.

Control+Z undoes changes to scenes, patch, cue list and outputs.

## Trying it without fixtures

In **Shows**, “Demo” opens a stage with 24 fixtures and ready-made scenes.

# Live

## Scenes

Click the card and it comes in with its fade, replacing the one that was on. The first nine also work with the keys 1 to 9.

- The ones that say **adds** go on top of whatever is on, and another click removes them. Where they coincide, the brightest wins.
- The three dots, or the right button: name, color, time, order, edit it or remove it from Live.
- “Remove from Live” only removes the button: the scene stays in the library and in the cue list. If it is one that adds and it is on, it also goes off.
- “+ Add scene” brings one from the library.
- The swatches below are the fixtures it lights.
- “Release scenes” fades everything to black.

## Cue list

The scenes in show order. **GO** or the space bar moves to the next one, the one with the green border; “BACK” or the backspace key returns to the previous one. Clicking any of them jumps to it.

In the three dots of each cue you can give it a note, a different fade time, or have it go to the next one by itself.

## Master and groups

**MASTER** lowers all the fixtures at once, and each group has its own. They are dragged from where they are, without jumping; with Shift, finer. Double-click sets them to full or to zero.

## Blackout

Turns off every fixture whatever the console is doing, and stops the fog. Press it again and they go back to how they were. It does not touch the channels held in “Channels”.

# Program

## Selecting fixtures

Click each one, drag around them or use the group buttons. Clicking the background clears the selection. The number on each fixture is its order: that is how effects and fan reach them.

With “Arrange” on, dragging moves them around the plan.

## Light, color and position

What you touch here **overrides the scenes** until you release it, and the real fixtures show it straight away.

- An untouched fixture is white: just raise the intensity.
- In “Position” they all move together and keep their shape. “Fan” spreads or crosses them.
- Gobos, wheel colors and other ranges appear by name if the fixture was imported from a file.

## Effects

They follow the **tempo** at the top: tap it along with the music. “Cycle” is how many beats it lasts, and “Spread” how far each fixture lags behind the previous one. Each fixture can have one intensity, one color and one movement effect.

## Saving

- **Everything you see now:** a complete scene, which replaces whatever is on.
- **Only what I have touched:** to add it to others. Good for a flash, a background color or an effect.

Both are kept in the library and, if you leave it ticked, in Live too.

## Changing an existing one

“Load scene…” brings it from the library. The fixtures show the changes as you make them. Then “Save to…” replaces it, “Save as new…” keeps the old one and makes another, and “Discard” leaves it as it was.

# Library

## All the scenes

Every scene in the show, whether or not it is in Live. Clicking one loads it in Program.

- **In Live** adds or removes its button.
- **Delete** erases it completely, with the cues that use it. This is the only place where scenes are deleted. Control+Z brings it back as long as you do not open another show or close Candela.

# Patch

## Adding

Choose the brand and model, or type part of the name at the top, and then the **mode**: the same one set in the fixture's menu. More than two thousand models are included, and no internet is needed.

Candela suggests the first free gap. Fixtures that overlap another one's channels appear in red. You can also click a free channel on the map.

The list was made by volunteers and may contain errors. “See its channels” lets you compare them with the manual, and “Copy and change…” lets you correct them: the corrected one is kept in **Own**.

If the fixture is not in the list:

- **Import:** a file from open-fixture-library.org (“Open Fixture Library JSON”) or from QLC+ (.qxf), with all its modes.
- **Enter it by hand:** the channels in the order of its manual. It is kept in “Own” for every show.

A bar with several pixels is all one color. To control each pixel separately, patch it as several RGB fixtures in a row.

## Finding out which is which

“Light up to test” sets that fixture to full, whatever the scenes are doing.

## Fixtures that point the wrong way

For those hanging upside down or facing the other way: “Invert pan” and “Invert tilt”.

# Channels

## What goes down the cable

The 512 channels of each universe with their value right now, from 0 to 255. Hover over one to see which fixture it belongs to.

## Holding a channel

Drag it up or down and it stays at that value, above the scenes and the blackout. It helps to find out what a channel does. Double-click releases it. It is not saved with the show.

# Outputs

## Art-Net and sACN

Over the network, wired rather than Wi-Fi. “Look for Art-Net nodes” shows the ones that respond and their universes: one click adds the output.

- A blank IP sends to everyone on the network in Art-Net, and by multicast in sACN. With many universes, it is better to use each node's IP.
- The first Art-Net universe is **0**; the first sACN one is **1**.
- If the computer has several network cards, choose the one the fixtures are on.

## USB cables

- **USB Pro:** Enttec DMX USB Pro and compatible. The more reliable of the two.
- **Basic USB:** Enttec Open DMX and other cables with an FTDI chip. The computer keeps the timing; if the fixtures flicker, you need one of the others.

If it is unplugged, it comes back by itself when you plug it in. If it says there is no permission and you have just installed Candela, unplug it and plug it in again.

## On closing

The fixtures are left without signal: some hold the last state and others go dark. You choose that in each fixture's menu.

# Controllers

## MIDI

Plug it in, press “Learn” on whatever you want to control and touch the button or fader. They work even with the window minimized.

A fader does nothing until it passes through the level set on the console: that way the light does not jump. Buttons with a light turn on with their scene.

# Shows

## One for each event

Each one has its own fixtures, scenes, cue list and outputs.

- **Save** and **Save as…**, as in any program.
- **Revert to saved** undoes everything changed since it was last saved.
- **New with these fixtures** is for another event in the same room: it also takes the scene library, with Live and the cue list empty.

When you open another one with unsaved changes, you are asked what to do with them.

## Taking it to another computer

“Export…” saves it to a file, and “Import…” opens it on the other computer, with the outputs switched off until you check them.

The files are in this folder:

```
~/.config/candela/espectaculos
```
