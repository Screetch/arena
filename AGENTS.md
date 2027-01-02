# arena

arena is a multiplayer game of arenas in 2D, in Rust, at its start. The workspace of cargo, `Cargo.toml`, keeps each
crate in `crates/`, and the crates of the game come one by one, each in a pull request. Today the workspace holds four
crates: `crates/arena-sim`, the shared simulation, which holds the map of the world, the clips of the figure, of its
effects, of the interface of the player and of the packs, the moves of the fighters and the hits of their shots, the
death of a fighter at 0 life, which keeps the animation of its death until it rises, whatever keys its player holds, and
its return after 100 steps at a point of the map, or at the end of the pause after the round in a mode with no respawn,
the packs of life and of death that the world places and that a fighter takes when he passes over one, the kills, the
deaths and the points of each fighter, the points of each team, the end of a round at the limit of kills of the world,
at the death that leaves the last team or the last fighter standing, or at a change of its map, the pause of 20 or 10
seconds at each end of a round, the pause of 20 seconds at a change of the map, and the lines of the log of the fights,
which a step makes for each kill, each leave of the world, each take of a pack of death, each end of a round and each
change of the map or of the mode, the streak of each fighter, its kills since its last death, which each new round sets
to 0, and the level of a kill, which a step starts right after the line of that kill, with its killer: 1 for the first
kill of a round, in each mode and whoever makes it, else 2, 3, 4, 5, 6 or 7 when the streak of its killer, with that
kill, passes 3, 6, 9, 13, 16 or 18, and none at 3 or less. Each level from 2 has a phrase that follows the name of the
killer, and `Level` of `crates/arena-sim` is the one home of the steps and of the phrases; `crates/arena-protocol`, the
messages between a client and the server and their codec;
`crates/arena-server`, the server, which holds a lobby and rooms. A player who signs in enters the lobby, and the server
tells each player there the rooms, each with its settings, the names of the players of the lobby and the last lines of
its chat when he enters it, and the rooms and the players again each time they change. From the lobby, a player creates
a room with its settings: its name, its mode, its limit of players, its limit of kills, its limit of score, its packs on
or off and its map.
The name loses the white space at its two ends, unless it is a control character, and holds 1 to 50 characters and no
control character, a tab or a new line at an end too. Two rooms can hold the same name. The mode is one of the five of
`Mode` of `crates/arena-sim`, in this order: DeathMatch, Team DeathMatch, Team DeathMatch w/ no respawn, Capture The
Flag and Last Man Standing. The limit of players is 4, 6, 8, 10, 12, 14 or 16, the limit of kills is 10, 20, 40, 60, 80
or 100, and the limit of score is 100, 200, 400, 600, 800 or 1000 points, as the lists `LIMITS`, `KILLS` and `SCORES` of
`crates/arena-protocol` say. The map is one of the list `MAPS` of
`crates/arena-sim`, which holds two maps, in this order: "Grey map" and "Dusk Valley".
Dusk Valley has the size, the blocks and the slope of the grey map, so only its look differs: each map of `MAPS` holds
its scenery, which the client alone reads. The server refuses a setting out of these rules with
its reason, and the player stays in the lobby. A player also joins a room by its id, unless it is full or does not
exist, or quick joins a room with a free place, else a new room with the default settings of `Settings::new` of
`crates/arena-protocol`: DeathMatch, 10 players, 20 kills, 200 points, packs and the first map, with a random name of
two words that
no other room holds. He says lines of at most 200 characters to the players of the lobby. He enters each room as a
spectator, its creator too. A leave takes him back to the lobby. Each room runs one game on the map and in the mode of
its settings, for at most its limit of players, with packs only when its settings ask for them, and ends a round as its
mode says. In DeathMatch, the kill that brings a fighter to the limit of kills of the room, or past it, ends the round,
so after a lower limit the next kill of a fighter that holds more kills ends it: the limit of score ends nothing there.
In Team DeathMatch, each kill gives 10 points to the team of its killer, and the kill that brings a team to the limit of
score of the room, or past it, ends the round: the limit of kills of a fighter ends nothing there. In Team DeathMatch w/
no respawn, Capture The Flag and Last Man Standing, neither limit ends anything. The world holds the two limits, which
travel with its state, so the shared simulation ends a round at the same kill on the server and in the prediction of the
client. In Team DeathMatch w/ no respawn and in Last Man Standing, a fighter that dies stays
down, on the pose of its death, for the 100 steps that a fighter waits before it rises, then its player becomes a
spectator until the next round, whatever role he asks then: his fighter rises with the others at the end of the pause
that follows the end of the round, in the role that he asked last. In Team DeathMatch w/ no respawn, the death after
which the red team has no fighter alive gives 1 point to the blue team and ends the round, else the death after which
the blue team has none gives 1 point to the red team and ends it, so the blue team wins when the last fighters of both
teams die at the same step. In Last Man Standing, the death after which at most one fighter is alive ends the round:
when a shot killed the fighter that entered the room first among those that died at that step, its killer gets 100
points of its own, and the fighter alive wins the round, else that killer, else nobody. A round of Capture The Flag ends
only at a change of its map. Capture The Flag alone has flags: the blue flag stands at its spot at the left of the map,
and the red flag at its spot at the right. A fighter alive that comes near the spot of the flag of the other team takes
that flag, which then shows on its back. No fighter takes the flag of its own team, and a spectator or a fighter that is
down takes none. A fighter alive that carries the flag of the other team captures it when it stands in the base of its
own team, around the spot of its own flag: its team gets 1 point, and the flag goes back to its spot. A flag also goes
back to its spot when its carrier dies or leaves the room, and both flags go back to their spots with no carrier at each
change of the map or of the mode and at the start of each round. A carrier that asks another class keeps the flag, since
the class changes only at its next rise, after the death that returned the flag. No flag moves during a pause. The
flags, their spots and their carriers are part of the state of the world, and each take, return and capture of a flag
reaches each client of the room with the step that made it, as the lines of the log do, though the log of the fights
does not show it. The client predicts a take of a flag by its own fighter, and ends it when the server did not make it.
The points of each team are one value of the state of the world for each team, which travels to each client: a kill in
Team DeathMatch, a round won in Team DeathMatch w/ no respawn and a capture of a flag in Capture The Flag give points to
a team. The mode is a part of the state of the world, so the shared simulation runs its rules on the server and in the
prediction of the client. In Team DeathMatch, Team DeathMatch w/ no respawn and Capture The Flag, each fighter is in the
blue team or in the red team, which the state of its fighter carries to each client. A world that starts in one of these
modes, or that changes to one, splits its fighters in the order in which they entered it: the first half, rounded down,
is red, and the rest is blue. A fighter that enters later joins the team with fewer fighters, the blue team on a tie,
and a leave moves nobody. In these three modes, a player also asks a team, blue or red, which the intents of one step
carry to the server: his fighter keeps its team, its spawns, the flag that it carries and its shots that pass through
the fighters of its team until its next rise, after its death or at the start of the next round, also after a pause, and
then rises in the team that he asked last, at a spawn of that team, in the role that he asked last. An ask of the team
that the fighter has ends the ask before it. A spectator who asks a team enters in it, and a player that a mode with no
respawn benched rises in it at the next round. The kills, the deaths and the points of the fighter go with it, the
points of each team stay with that team, and no rule balances the teams. Each split of the fighters in teams, at a
start, at a change of the mode or at a change of the map, takes each ask away, since a team that the intents of each
step held would ask again at once. In DeathMatch and Last Man Standing, an ask changes nothing. The client predicts the
rise of the fighter of its player in the team that he asked. In these three modes, the bar of the menu shows the button
of the team at the left of CONTINUE, `TEAM: BLUE` or `TEAM: RED` with two arrows after it, in blue or in red, and the
hint `Escape, or CONTINUE !` with no arrow. The button shows the team that the player asks at that step, else the team
of the next rise of his fighter in the world that the client predicts: the team that he asked last, else the team of his
fighter, else, for a spectator, the team in which his fighter would enter. A click on it, by the creator or by another
player, asks the other team and keeps the menu open, and the split of a change of the mode or of the map shows on it. In
DeathMatch and Last Man Standing, the bar shows no button of the team, and the hint `Escape, or click CONTINUE !` with
its arrow. A change of the mode while the menu shows adds or takes off the button in the next frame. Strokes draw the
two arrows in the native and in the web client, since the bold Arial of macOS and of Windows holds no glyph for them. A
shot passes through each fighter of the team of its thrower, with no damage, no point and no "HIT!", and a
fighter of a team rises at one of the four spawns of its team, at the left of the map for the blue team and at its right
for the red team, which the chance of the world chooses. In DeathMatch and Last Man Standing, a fighter has no team and
rises at one of the `SPAWNS` of `crates/arena-sim`. A kill counts for its killer, and a fall out of the world, a flight
out of its top and a take of a pack of death count for nobody. Each fighter counts a death, and 5 points less, at each
step where its life falls to 0, by any of these causes, and a tenth of a point for each point of damage of each hit of
its shots on another fighter, a parried hit too, though a shield takes the damage of most shots. Its points can fall
under 0, and its score, the one value that a client reads, is its points truncated toward 0. The step that ends a round
logs `<name> won the round` in DeathMatch and in Last Man Standing, with the name that the fighter had then, and `Blue
team won the round` or `Red team won the round` in the two modes of Team DeathMatch, while `The round ended` is the line
of a round that ends with no winner. That step starts a pause of 20 seconds, or 10 in Last Man Standing, whose seconds
left the state of the world gives to each client. During it, each fighter takes only its aim: its keys and its button
count as let go, and it takes no weapon until the first step after the pause. A key or the button that its player holds
through the pause acts again only once he lets it go and presses it again. A fighter that is down stays down, and a
death counts for its fighter but for no mode: it ends no round and gives no point to a team. At the last step of the
pause, each fighter, in the role that its player asked last, unless he asked the spectator and becomes one, and the
fighter of each spectator who asked a role, comes back at a point of the map with its full life and with no death
counted, the shots, the effects and the drops in flight end, and the packs place again. The new round sets to 0 the
kills and the deaths of each fighter and of each spectator in DeathMatch and in Last Man Standing, and the points of the
teams in Team DeathMatch, and nothing else: in each mode, the points of each fighter go on, and in Team DeathMatch w/ no
respawn and in Capture The Flag, nothing goes back to 0. The next round starts at the next step. Its creator changes its
map, to one of `MAPS`, or its mode, also to the map or the mode that it plays already: the room takes it in its
settings, which the lobby lists at once, and the step of the change logs `<name> changed the map` or `<name> changed the
mode` first, with the name that the creator had then. Each fighter stays where it stands, with its life, its kills, its
deaths and its points, the fighters split again in teams, the first half in their order of entry red and the rest blue,
and the points of the teams go back to 0. A change of the map ends the round with no winner, also during a pause, and
starts a pause of 20 seconds in each mode, at whose end the next round starts as after a win. A change of the mode ends
no round, and a pause that plays goes on: each fighter takes the rule of a rise of the new mode, and the spawns of its
new team at its next rise. A new map leaves no mark of the old one: its stuck shots and its stains end. A change of the
map or of the mode keeps the two limits of the room, each of which holds in its own mode. Its creator also changes its
limit of kills, to one of `KILLS`, and its limit of score, to one of `SCORES`, while the room plays, each with a change
of its own, `Change::Kills` or `Change::Score` of `crates/arena-protocol`: the room takes it in its settings, which the
lobby lists at once, and its world takes it from the next kill. A change of a limit ends no round, starts none, logs no
line, moves no fighter and sets nothing to 0, and during the pause it holds for the next round. The server refuses a
change from a player who is not the creator, a map out of `MAPS` and a limit out of `KILLS` or of `SCORES`, each with
its reason, and changes nothing. The room sends the state of its world, which gives the map of the room,
the kills, the deaths, the points and the streak
of each fighter, whether the round had its first kill, the
points of each team, the seconds left of a pause and the step of the world, which counts from the start of the world and
goes on across the rounds, to its own players alone, goes to the player who entered it first after its creator when the
creator leaves, and ends with its last player. Each level of a kill reaches each client of the room with the step that
made it, as the lines of the log do. It tells each of its players who plays in it, each player with his id and
his name, in the order in which they entered it, its creator first, when he enters it and each time a player enters it
or leaves it, and a player finds himself there by the id of his sign-in. Its creator kicks a player of the room by his
id: the server takes that player and his fighter out of the room as a leave does, tells the other players their new
list, and puts him back in the lobby, where his client learns that the creator kicked him and from which room, and from
which he can join that room again, as any room. The server refuses a kick from a player who is not the creator, of the
creator himself and of an id that is not in the room, each with its reason, and changes nothing. A request of a room
from a player in the lobby, as the intents that the client of a kicked player sends before it learns of the kick, does
nothing. A player of a room says lines of 1 to 150 characters with no control character, as `talked` and
`ROOM_LINE_MOST` of `crates/arena-protocol` say, beside `spoken` and `LINE_MOST` of the lobby, on one of the two
channels of `Channel`: All, to each player of the room, the spectators too, or Team, to each player whose fighter holds
the team of his own fighter, him too. A player has a team while his fighter holds one in the world, and never as a
spectator. The server sends each line that it takes at once to the players of its channel, with the name of its speaker,
the team of his fighter at the step where it takes the line, or none, and its channel, and to no player of the lobby or
of another room, as a line of the lobby goes to no player of a room. It keeps no line of a room, so a player gets only
the lines said after he entered it. It refuses a line out of these rules, and a line on Team from a player whose fighter
holds no team at that step, each with its reason. The client keeps the last of these lists until its player goes back to the lobby, and no screen shows it yet.
The server keeps the link of a client for as long as its connection lives: it sends the client a ping of WebSocket each
second, counts each frame of the client as a sign of life, a pong too, and ends the link of a connection that sends
nothing for 5 seconds, so a player who sends no intents stays on the server; and `crates/arena-client`, the client,
which shows its sign-in screen, then the lobby of that server. The sign-in screen is a dark window with a red glow
about the middle, and the logo ARENA over the form: the label `Login name :`, the field of the name, the red button
`LOGIN !`, and a refusal in red under the form, while the field has a red border. The logo comes from the file
`crates/arena-client/src/login/logo.svg`, which the client reads at its build and the one asset of the client, and the
logo and the form stand at the centre of the window together. The lobby and the screen that creates a room lie on the
same dark window with its red glow, which shows through their stage, and each other mark of these screens stays on it.
The lobby shows the rooms, each with its name, the code of its mode (DM,
TDM, TDMNR, CTF or LMS), its count of players and its map, the buttons Quick Join and "Create a new room", the players
of the lobby and its chat, whose field sends a line with Enter, a line that shows when the server sends it back. A click
on Quick Join or on the row of a room asks the server. "Create a new room" opens the screen that creates a room and asks
the server nothing: there the player gives the name of his room, of at most 50 characters, its limit of players, its
packs, its map, which a list gives in the order of `MAPS`,
its mode, which a list gives in the order of `Mode` of `crates/arena-sim`, and the limit of that mode, on the
line under the limit of players, which follows the mode that the list of the modes holds: `Kills limit:` and the
values of `KILLS`, 20 by default, in DeathMatch, `Score limit:` and the values of `SCORES`, 200 by default, in Team
DeathMatch, and `Limit:` and a list that holds `None` alone and opens nothing in the three other modes. The three lists
stand at one place, and each keeps its choice while the mode changes and comes back. He sees the rule of that mode,
with the limit of kills or the limit of score where the rule names it, the row of his room before the first room of
the server and a line of its settings, with `Kills <n>` in DeathMatch, `Score <n>` in Team DeathMatch and no limit in
the other modes, and START, or Enter, asks the server for the room with the two limits that the two lists hold, in
each mode, while Cancel, or Escape, shows the lobby again.
A refusal of the server shows on that screen until he changes a setting. The client plays in the room where the
server puts the player, under the name with which he signs in, with the keys and the mouse, until he leaves, or until
the creator of the room kicks him there, and the chat of the lobby then shows him alone, in grey, the line `You were
kicked from <name of the room>`. In a room, Escape opens the menu over the view of the world, which goes on under it,
and the menu opens so at once when the player enters the room. The client then lets go each key and the button of its
player and sends these intents at once. While the menu shows, it takes each key and the wheel, and shows the pointer of
the system, a hand over each part that a click uses. CONTINUE or Escape closes the menu, and "Exit to the lobby" takes
the player back to the lobby. The menu sets the volume of the sound, with its button and its slider, and the quality of
the graphics, High, Medium or Low, which the client keeps for the whole session: no sound plays yet. The next frame
draws at the quality that the player chose, in the native and in the web client. High draws each part of a frame of
play. Medium measures each cell of a figure, of an effect, of a drop, of a pack, of the bar of life and of the pointer
at 3 by 3 points in place of 4 by 4, and the figures cast no shadow. Low measures each cell at 2 by 2 points, the
figures cast no shadow, and the word "HIT!" has no glow. On Dusk Valley, Medium draws no mist, and Low draws no mist and
the grass of one column in two. In a busy fight, a frame at Medium does about 60 percent of the
work of a frame at High on the processor, and a frame at Low about 30 percent. The quality changes only what the client
draws, and never what it sends. It shows the players of the room, its creator first, with "(you)" after the name of the
player, and the map and the full name of the mode of the room, as the last state of its world that the client shows
gives it. Its creator chooses a row, a map in the list of the maps, which opens on the map of the room,
a mode in the list of the five modes, which opens on the mode of the room, and a
limit in the list of the limit under it, `Limit:`, which follows the mode that plays in the room and not the mode that
the list of the modes holds: `10 kills` to `100 kills` in DeathMatch, `100 points` to `1000 points` in Team
DeathMatch, and `None`, faded with its head and its button, in the three other modes. It opens on the limit of the
room, which the client keeps from the last state of its world that it shows as the server decided it, else from the
settings of the room, under its row, or above it when the menu has no room under it. Each list takes the arrows, Enter
and Escape as the lists of the screen that creates a room do. Kick sends the kick of the player of that row and keeps
the menu open, whose rows follow the players that the server sends next. Change mode sends the mode that its list holds
and keeps the menu open: the row of the limit, its list and the button of the team follow the new mode in the next
frame after the server gives it. Change map and Change limit send the map and the limit that their lists hold, and
close the menu. For another player, that part shows faded, and a click on it sends nothing and shows the note "You're
not the host". A refusal of the server shows its reason in that
note. The menu also shows the help of the keys. It also shows the four cards of the classes, Spectator, Ninja, Warrior
and Mage, over the box of the powers of the class under the pointer, else of the chosen class: its life and what its
special and its three weapons do. Each card of a role shows the figure of its class in characters, with its first
weapon. The figure of the chosen card and of the card under the pointer shows in full light and moves at each step of
the world, and the others stay still and faded. The chosen card shows the role that the player asked last, and the card
of the spectator is the chosen one while he asked none or asked the spectator. A click on the card of a role, or 1, 2 or
3 of the row or of the numpad by their place, asks that role, and the menu closes, as CONTINUE does, also for the role
that he asked already and while his fighter is down. His fighter keeps its role and its weapon until its next rise,
after its death or at the start of the next round, and rises then in the role that he asked last, with its first weapon:
only a spectator enters at once, as below. A click on the card of the spectator, or 0 of the row or of the numpad by its
place, closes the menu too: the fighter plays on until its next death, then its player becomes a spectator in place of
its rise, and a spectator stays one. The keys of a move count by their place on the keyboard: the places of W, A, S and
D of a QWERTY keyboard, which are Z, Q, S and D on an AZERTY keyboard, move the fighter, as the arrows do. Space, Shift
and 0 of the numpad play the special. 1, 2 and 3 of the row and of the numpad take a weapon, by their place too, and the
wheel takes the next or the last weapon. + and - zoom, by their character. C does nothing, since the class changes only
on the menu. Enter opens the field of the chat of the room, unless Shift, Command or Control is held, and the client then
lets go each key and the button of its player and sends these intents at once. While the field is open, it takes each
key: a character adds to its text while it holds fewer than 150 characters, Backspace takes off the last one, Tab
switches between the channels All and Team while the player has a team and shows no board, Enter sends a line that
holds a character on its channel and closes the field, or closes it with no line, and Escape closes it with no line
and opens no menu. A press of the button then fires no shot, and the aim follows the pointer. While the menu shows,
the chat takes no key. The web client takes the same keys.
It draws the map that its room plays, from the settings of the room until its
first state, then from each state of its world that it shows, so a change of the map draws the new map in the next
frame after the server gives it, with no tile of the old one: the grey map in grey stone on a plain back of `#2b2f3a`,
and Dusk Valley in earth, with its top, its band of humus, its spots, its stones and its roots, which a seeded
generator places so that each client draws the same ground. Behind Dusk Valley, it draws five layers in characters, the
farthest first: a sky at dusk with its sun and its stars, clouds that drift by 5 units at each second of the time of the
window, mountains, hills and a near ground, each at its own parallax. The map and each layer draw on square cells of 2
units, each a whole number of pixels and at least 4 pixels, so a view from far draws a cell larger than 2 units. It
measures each tile of 48 by 48 cells of a layer once for each zoom, keeps the last 40 of each layer, or twice the tiles
that the layer shows when it shows more than 20, and measures at most 8 new tiles in a frame. The grey map draws
no layer, and the quality of the graphics changes neither the ground nor the layers. On Dusk Valley, it also draws the
scenery that lives on the map, in bold characters of the monospace font of the cells, 2 units high, or more so that a
character holds at least 4 pixels, and at most 9 units. Each shape keeps the size that it has in characters of 9 units,
and a smaller character writes it with more characters: more rows of grass, of reeds and of water, a block of characters
for each character of a bush, and more characters side by side for a leaf and for the head of a reed. It draws them
after the ground and the stuck shots and before the stains, the packs, the halos and the fighters: the fog over the
floor in 12 bands and its mist, four ponds on the floor with their bank, their dark water, their rows of water, their
reeds, their splashes, their
ripples and the reflection of each fighter near them, which the graphics adapter turns upside down about the floor,
squashes to 85 percent of its height and cuts to the water, a tuft of grass each 3 units on each top of a solid part,
the bushes and the leaves. The wind bends the
grass, the reeds, the bushes and the leaves at rest at the time of the window. At each step, each fighter that the client
shows kicks up the leaves near its feet when it runs or lands, and splashes a pond when it lands in it or wades through
it. These marks are the client's alone: the world does not change, and the server holds and sends none of them. A hash
of the scenery takes the sine rounded to the nearest number, as a browser gives it, so each client places the same
scenery. A frame writes on the processor only a character that the client does not hold yet, and the graphics adapter
places each character and stretches each plain rectangle of one pixel. The grey map draws no such scenery.
Each fighter, its shots, its effects, their particles and their smoke, each pack, each flag and the bar of life draw
in cells of 2 units of the world, as the pointer and the image of a level do. A cell stays at least 4 pixels high and 3
wide, so a view from far draws these parts in larger cells. A part that would hold more than 40000 cells takes larger
cells, so that it holds at most 40000 and shows.
It draws the world of the server as characters, with the name of each
fighter over its figure, under the figure of each fighter of a team, in the three modes of teams, a halo of the colour
of its team, a disc that fades from its middle to its edge, at the opacity of its fighter, which the graphics adapter
draws and which no quality of the graphics changes, in Capture The Flag each flag in characters, which the quality of
the graphics changes as it changes a figure, at its spot over the fighters, their shots and their effects while no
fighter carries it, and on the back of its carrier, the bar of the life of the player over his own fighter, a red veil
over the whole view that fades in a quarter of a second each time a shot wounds his own fighter, the word "HIT!" over
his own fighter, a short white streak and the word with a yellow glow, which shrinks and fades in less than a second,
each time a shot of his own fighter strikes another fighter, a parried shot too, each fighter that is down at half
opacity, while his own fighter is down a screen with the name of his killer over the full veil, with the view on that
killer, a log of the fights at the top right of the view, and a pointer of the game in place of the pointer of the
system, which shows the wheel of the three weapons for a moment each time the player takes a weapon, by 1, 2 or 3 or by
the wheel of the mouse, and only its round aim at a change of the role and at a rise. The log shows the last 4 lines
that the server sent, one for each kill, each fall out of the world, each flight out of its top, each take of a pack of
death, each end of a round and each change of the map or of the mode, with the names that the fighters had then, the
names of the fighters and of the teams in bold, in yellow when the fighter of the player killed, won the round or
changed the map or the mode, or when his team won the round, in red when it died, and in grey else, as for a round that
another team won or that ended with no winner. The lines of the first state that the client gets in a room enter the log
at once, as a change of the map before that state. When the fighter of the player kills another, `You killed` and the
name of that fighter show at the top of the view, in its middle, for 3 seconds, then fade in 4 seconds. At each kill of
the levels 2 to 7 that the server sends, by any fighter, the name that its killer had then and the phrase of its level
show in that place as one text, in red and not bold, for each player of the room, spectators too, with the same time and
fade: the phrase takes the place of `You killed` of the same step and of each message before it, and a later kill of the
player or a later phrase takes its place. The client shows no phrase from its prediction. At each kill of his own
fighter that has a level, 1 to 7, and that the server sends, the client of the player alone shows the image of that
level under that text, which stays readable over it: a word or a face of blood, a clip of the book of the interface that
shakes, grows, then fades in 58 steps, drawn in characters alone, on the stage of that text. A later level of his
fighter shows its own image from the frame that the clip shows. The client shows no image from its prediction, and the
quality of the graphics changes the image as it changes a flag. A spectator is a player of a room with no fighter in its
world, the role 0. Each player enters a room as one, and Escape on the menu that opens then leaves him one. A spectator
has no figure, no name over it, no bar of life, no shot, no special, no weapon and no wheel of weapons. He takes no hit
and no pack, falls out of nothing, counts no kill, no death and no point, has no team, and no line of the log names him,
so each mode counts only the fighters, and a spectator is never alive for the end of a round. He sees no pointer of the
game, which the pointer of the system replaces, no veil, no "HIT!", no screen of death, no image of a level and no `You
killed`, though he sees each phrase of a streak, while the button INFO, Tab, the board and the log of the fights show as
for a fighter.
With no fighter to follow, the keys of a move, by their place as for a fighter, move his view by 20 units at each step:
its top left corner stays from 0 to the width of the world less the width of the view in x, and from 150 units over the
top of the world to its height less the height of the view in y, and a view larger than the world stays centred on it.
His view starts at the top left corner of the world when he enters, and when a fighter becomes a spectator. The view is
the client's alone, and sends nothing to the server. When a spectator asks a role on the menu, by its card or by 1, 2 or
3, his fighter enters the world at the next step in that role with its first weapon, its full life and no death counted,
at a spawn of its team, which the team with fewer fighters gives, or at one of the spawns of the map with no team. In
Team DeathMatch w/ no respawn and Last Man Standing while a round plays, and in each mode during the pause at the end of
a round, he stays a spectator, and his fighter enters at the start of the next round. A round of these two modes plays
while a death can still end it, as while a fighter of each team is alive or two fighters are: with fewer, no next round
would come, so his fighter enters at the next step. A change of the mode or of the map starts no round, so he waits
through it while the mode that plays then, or its pause, holds him. In these two modes, a fighter that dies stays down
on the pose of its death for the 100 steps that a fighter waits before it rises, then its player becomes a spectator
with the kills, the deaths and the points of his fighter until the next round, at which his fighter rises in the role
that he asked last. In a room, the button INFO stands at the top left of the view, at the scale of the interface of the
player. While the pointer stands over it, while the player holds Tab, or during the pause at the end of a round, a veil
darkens the view and the board of the scores shows at its centre, over the log of the fights and under the pointer of
the game. Its head shows the title Scores at its top left, with the mode and the map of the room under it, the word
Time and the time since the start of its game, which a new round does not restart, together at the middle of the line
of the title, and the name of the room at the right end of that line, over the column of the scores. Under its head,
the board shows one row for each player of the room, the most kills first, in the order in which they entered it for the
same kills, with his rank, his name, with " *dead*" while his fighter is down, his class, and his kills, his deaths and
his score. The spectators come after the fighters, the most kills first too, each with Spectator and the kills, the
deaths and the score that he holds in the round, and a player that the world of the shown state does not hold yet shows
as a spectator with nothing counted. A player that a mode with no respawn benched keeps the row of his fighter, down,
grey and with " *dead*", with its class, among the fighters and in the column of his team, though the world holds him as
a spectator, until the next round, or until a change of the map or of the mode splits the fighters again. On the whole
width, the row of the player is orange, and the texts of a fighter that is down are grey. In a mode with no team, the
board holds 15 rows: with more players, it shows the first 14, the row of the player in place of the last one when he is
not among them, and the count of the others. In a mode of teams, the time, or the seconds left of the pause, stands at
the right of the head under the name of the room, and the points of the blue team, a colon and the points of the red
team stand at its middle, each in the ink of its team, over their unit: `points · 10 per kill` in Team DeathMatch,
`rounds won` in Team DeathMatch w/ no respawn and `captures` in Capture The Flag. The mode and the map shrink so that
they end before that unit. Under the head, the two teams stand face to face in two columns, the blue team at the left,
each under its name, BLUE TEAM or RED TEAM, and in Team DeathMatch w/ no respawn under the count of its fighters alive
over the count of its rows. A row of a column holds the rank of the player in his team, his name, in Capture The Flag a
flag in the ink of the team of the flag that he carries, and his kills, his deaths and his score, with no class. It is
blue or red, and the row of the player has an edge of orange inside it. Each column shows the rows that fit above the
spectators, with the row of the player and the count of the others as above, and the spectators come under the deeper
column, on the whole width, with no rank. Its values are those of the world that the client shows as the server
decided it, never its prediction, and its room, mode and map are those that the server gave when the player entered the
room. A press on the button plays as anywhere else in the view. During the pause, the title of the board says Round
ended, and the seconds left of the pause take the place of the time. A pointer that leaves the button or the window, a
release of Tab, and a window or a tab that loses the focus shut the board in the next frame, unless the pause holds it,
and the board shuts at the next round unless the pointer or Tab holds it. While the menu shows, neither the button nor
the board shows, and Tab does nothing. In a browser, Tab and Enter keep the focus in the canvas. The quality of the graphics
changes nothing of the button and of the board, and a frame draws on the processor only the parts of the board that
change. The line of the score stands at the top of the view, in its middle, at the scale of the interface of the player,
while the board does not show: in a mode of teams, `Blue` and the points of the blue team in blue, a dot, and the points
of the red team and `Red` in red, with under them the name of the mode and its goal, `first to` the limit of score in
Team DeathMatch, `rounds won` in Team DeathMatch w/ no respawn and `captures` in Capture The Flag; in DeathMatch, the
name of the mode and `first to` the limit of kills and `kills`, each limit as the client keeps it last, so the line
follows a change at once; and in Last Man Standing, the name of the mode and
the count of the fighters alive. Notes show over the view and over the board. At the top left of the view, over the log
of the fights and under the board, the chat of the room shows each line that the server sends to the player, his own
lines too, and each refusal of one of his lines, on a stage of 700 by 500 units that fits the view as the log of the
fights does. A line reads `<name> : <text>`, with `[team] ` before the name on the channel Team: the name and
`[team]` in the colour of the team of the speaker, `#89adfe` for blue, `#fe8989` for red and white with no team, and
the rest in white, each part with a black shadow, in the sans-serif font of the system at 11 units, wrapped to the
width of the log. The client keeps the last 100 lines, and the chat is empty each time the player enters a room.
Closed, the chat shows its 5 newest rows, the newest at the top, and never fades. Open, it shows its 13 newest rows
under the two tabs, All and Team, and the field, with the text of the player, its caret that blinks each 21 steps, and
the hint `Tab: switch · Enter: send · Esc: cancel` while the text leaves it room. The tab of the channel and the edge
of the field take the colour of the team of the player while the channel is Team. While the player has no team, as a
spectator or in a mode with no teams, the tab Team shows at 40 percent and each opening of the field sets the channel
to All, else the channel stays from one opening to the next. The team of the player comes from the last state of the
world that the client shows as the server decided it. A frame draws on the processor only a line, a tab or a field
whose marks change, and the quality of the graphics changes nothing of the chat. In Capture The Flag, each take, return and
capture of a flag shows a note near the top of the view: `You have the enemy flag !` to its carrier, `The enemy has your
flag !` to the team of a flag that another fighter took, `Flag returned to its place` to each player, and at a capture
`They stole your flag =(` to the team of the flag and `+1 for your team !` to the other team, while a player with no
team sees no note of a take of another and of a capture. The end of each round shows a note at the middle of the view:
`BLUE TEAM WINS` or `RED TEAM WINS`, which a spectator does not see, `YOU WIN`, the name of the winner in capitals and
`WINS`, or `ROUND ENDED` with no winner. A note is a text in bold with a black edge and a glow, over a bar of the colour
of the glow. It comes to its place in a quarter of a second, a note of a flag from above and a note of a win from a
larger size, while it fades in and its bar grows, shows whole until its first second ends, then fades out in 5 seconds,
and a new note takes the place of the note at its place. The line and the notes follow the world that the client shows
as the server decided it, the menu hides them, and the quality of the graphics changes nothing of them. A frame draws on
the processor only a text of the line whose value changes, and the text and the bar of a note once, which the graphics
adapter then moves, stretches and fades. When its window or its tab loses the focus or stops to show, the client lets go
each key and the button of its player and sends these intents at once, plays on each second with no drawing while it
shows no frame, and shows the last state of the server at once when it shows again. The client predicts the fighter of
its player: it shows at once the moves of that fighter and what it starts, its shots, its effects, the effects of its
specials, the packs that it takes and its "HIT!" when one of its shots strikes another fighter, and it ends each of
these starts that the server did not make, and each of these starts that a new round ends. It shows the rest about 100
ms in the past, as the server decided it: each other fighter, with a warp at the step of the warp and the return of each
fighter at the step of a new round, at the end of a pause, what each other fighter starts, the hits of each shot, the
lines of the log, the life of the player, his veil and his death. Claude Code reads this file through `CLAUDE.md`, which
holds only `@AGENTS.md`.

The shape of the game is fixed, and each crate serves it:

- One central server is the one authority of each game. A client sends the intents of its player, and the server
  decides. A client can predict a result and correct it when the server answers, but it never decides.
- The server holds rooms. A player creates a room with its name, its mode, its map and its limits, and he can then
  change its mode and kick a player, but the room runs on the server. No player hosts a game on his machine.
- Each room runs one world of the shared simulation at a fixed step, and the server sends its state to the clients of
  the room.
- The modes are DeathMatch, Team DeathMatch, Team DeathMatch w/ no respawn, Capture The Flag and Last Man Standing.
- One server serves about 200 players at once, on a small machine.
- The simulation, with the map, the physics, the classes, the weapons, the projectiles and the modes, runs in 2D in a
  deterministic crate that the server and the client share, `crates/arena-sim`, which depends on no window, no graphics
  adapter and no network. So a prediction of the client and the decision of the server come from the same code.
- The collisions of the simulation are tests of points against the map: a point is solid when a block or the ramp
  covers it. The moves probe a few points around a body at each step, with the numbers truncated where the rules
  truncate them, so that the same steps give the same state on each machine. No physics engine for now: a later item
  may add one for free bodies, never for the fighters.
- The client opens its window with winit and draws with wgpu.
- The same client runs in a browser, built for WebAssembly: its window is a canvas of the page, wgpu draws there with
  WebGPU, else with WebGL2, the browser draws its glyphs from the fonts of the system, and the WebSocket of the page
  carries the messages to the server. Only the start, the window, the time, the transport and the source of the glyphs
  differ from the native client, so a web client and a native client play in the same game on the same server.
- The game does not use Bevy.

The files beside the crates:

- `rust-toolchain.toml` pins the one Rust of every build, here and in CI, with clippy, rustfmt and
  `llvm-tools-preview`, which the coverage needs, and the target `wasm32-unknown-unknown` of the web client.
- `Cargo.toml` holds the one version of the workspace, its edition, and the bar of the Rust in
  `[workspace.lints]`. Each crate takes them with `workspace = true`, and has `publish = false`. `rustfmt.toml` holds
  the format of the Rust: a width of 100 and two spaces.
- `.cargo/config.toml` is the one home of the bar of the coverage of the Rust: its alias `cargo coverage` runs the
  tests of the workspace and measures them in the same run.
- `script/` holds the tools of the gates and of the workers: scripts of sh, and `script/title.py`, which the
  `python3` of the system runs with no package.
- `script/hooks/` holds the hooks of git: `pre-commit` runs the guards of the gates before a commit.
- `.github/` holds the workflows, their actions, the rules of a pull request in `.github/pull_request_template.md`,
  and the forms of an issue in `.github/ISSUE_TEMPLATE/`: a defect and a request.
- `CHANGELOG.md` holds the releases, which release-please writes from `release-please-config.json` and
  `.release-please-manifest.json`.
- `.furb/config.json` names the extensions of the agents that work here, in `.furb/extensions/`: `pr` opens or updates
  the pull request of a branch with the template and waits for its checks, and `conductor` gives each item of the
  work to a worker on a chain of its own, in a worktree of its own, and tends the pull request of each worker.

## The meanings

The owner is the source of truth of what a word means, and a name serves its meaning strictly. When a name of the code
does not serve its meaning, the name is wrong, and the name changes.

- The authority of a state is the one process that decides it. The authority of the state of each room is the server.
  A client is never an authority.
- An intent is what a client asks for its player, as a move, a jump or a shot. The server checks it and decides what
  it changes. An intent is never a fact of the world.
- A room is one game on the server, with its creator, its mode, its map and its players. Two rooms share no state of
  their worlds.
- The creator of a room is the player who made it, or the player to whom the server gives it when he leaves. He rules
  the settings and the players of the room, never the state of its world.
- A mode is the set of rules of a game in a room: who fights whom, what scores, and when a round ends.
- Deterministic means that the same state and the same inputs give the same result on the server and on each client.
  The shared crate of the simulation is deterministic, and code that breaks that is a defect.
- The doors of arena are the public items of each crate and the messages between a client and the server. A change
  that forces a caller of a door to change code is a breaking change, as the template of a pull request says.

## The bar

You are not here to please the owner, and not here to reach a green gate as fast as possible. You are here to reach
perfection, whatever the effort and the time. When two shapes both pass every gate, the one that serves the meaning of
every word is the one, and a shape that is green and incoherent is not done.

Read the whole of each crate that you change and list each incoherence: a truth with two homes, a word with two
meanings, a part held by the wrong owner. Probe each, build its reshape, and measure its size and the tests. Keep what
adds coherence, then read it again.

The bar of the Rust lives in the lints of `Cargo.toml` and in `rustfmt.toml`, and the gates hold it with
`-D warnings`. Read them before you write or change a Rust file. A module that must break a lint holds an `expect` with
its reason at its top, and never an `allow`.

A screen of the client draws on the processor only the part that changes. It keeps the texture of each of its parts and
draws again only a part whose marks change, so a frame with no change draws nothing on the processor. A plain rectangle,
or the closed edge of one, that starts a part, as the veil of the menu, a panel, the back of a card or its edge, costs
the processor only its corners and one line of pixels across each side and its middle, which the graphics adapter
stretches.

Words of a person in a session are private. Never quote them, translate them or attribute them in code, docs, skills,
commits, PRs or issues: state the rule they carry, in plain English.

## Skills

The skills of the project stand in `.agents/skills/`, one folder for each, with its `SKILL.md`. Claude Code reads
them through `.claude/skills`, a link to that folder. Read a skill before the work that it serves:

- Before you write or change a Rust file, read `rust`.
- Before you design or write a change, read `ponytail` and `expert`.
- Before you review a design note or a diff, read `ponytail-review` and `expert`.
- Before you write, change or review a test, read `test-audit`, and `testing` to choose the checks of a change.
- Before you make or change a stack of pull requests, read `gh-stack`.

`expert` names the other skills of each task, and the rules of arena that win over them.

## Questions of the owner

A question of the owner about a state or a delay, as "Why is it not built yet?", "Is it fine?" or "Why is this chain
paused?", most often points at a defect of the agent that he asks, and he wants that defect fixed durably. Read it as
that request. Fix the state at once, find the cause in your own work, make its durable fix at once (a change of the
instructions, of a tool or of a test, in a pull request), read the state again to verify, and only then answer, with
the fix and its proof. An answer that only explains is not done.

## The tests

- The tests of a crate drive it as its callers do, and assert exact values. A test never weakens an assertion to
  pass: a test that the code fails stays red until the code, or the rule that the test holds, is right.
- The tests of a module of Rust stand beside it, in its `mod tests`, as in `crates/arena-sim/src/map.rs`. The tests
  that need a browser stand in `crates/arena-client/tests/`, since the other tests of the client build only for a
  system: `sh script/web.sh test` runs them, and the coverage, which measures the native code, does not.
- `cargo coverage` runs the tests of the workspace in the run that measures them, and fails under 100 percent of the
  lines, the functions and the regions. Each job of the gates that runs the tests of the Rust runs it, so no test runs
  with no measure. A gap closes with a test, or with the removal of the code that no caller needs, and never with a
  lower bar.
- A test that draws renders to a texture, never to a window, so it opens nothing on the screen of the machine. It needs
  a graphics adapter: on Linux, Mesa gives lavapipe, in the package `mesa-vulkan-drivers`, which the suite installs
  with `fonts-dejavu-core`, the monospace font of the test of the font.
- A helper that only one file needs lives in that file.
- A test of speed compares two times that it measures in one run, and takes the least of several runs of each, or
  better counts the work that the code does, which no load changes. A bound in seconds fails on a machine under load.
  A test of a process that a timeout ends gives it a limit that a loaded machine cannot cross.

## Commands

Run every command from the root of the repository.

Set the timeout of each command, and the bound of each wait, to about twice the time that the step should take, never a
round 600 or 900 seconds in case: a ceiling that is too large hides a hang for as long. Make a step that can take
minutes print its progress, so that a hang shows at once.

Search the code with `git grep`, which reads the tracked files alone, and never with `grep -r` or `rg` on the root. A
worktree holds `target/`, and a walk of it takes minutes and ends at the timeout. To search an ignored or an untracked
file, give `grep -r` the path of a folder, as `crates`.

Never end a process by its name or by a pattern of its command line: not `pkill`, not `killall`, not `pkill -f`. A
pattern matches the windows of the owner, the processes of other workers and your own shell, whose command line holds
the pattern. Start a process that you may need to end with its pid written to `$TMPDIR`, or in a process group of its
own, and end that pid or that group alone.

The faults below come back on this machine:

- When git refuses a push over SSH, push over HTTPS with the credential helper of gh and a lease on the full sha of the
  remote branch: `git -c credential.helper= -c credential.helper='!gh auth git-credential' push
  --force-with-lease=<branch>:<sha> https://github.com/<owner>/<repo>.git HEAD:refs/heads/<branch>`. A push to a URL
  moves no tracking ref, so fetch the branch after it.
- `gh run view --log-failed` refuses while the run still runs. Take the id of a job from `gh run view <run> --json
  jobs`, then read `gh api repos/<owner>/<repo>/actions/jobs/<id>/logs`.
- macOS has no `timeout` and no `flock`, and its `sed` needs `sed -i ''` to edit in place.
- Every worktree of the clone shares one git stash and one set of ref locks. Run no `git stash`, since a pop can take
  the entry of another branch: to run a check on the old code, save your change with `git diff > $TMPDIR/p.patch`, run
  `git checkout -- <file>`, run the check, then `git apply $TMPDIR/p.patch`. A git command that fails with `cannot lock
  ref` met another worker: run it again after a few seconds.

Make a small change, run the checks that it touches, and compare a check that fails with the base before the change:
fix what your change broke, and report what was broken before.

- `script/worktree.sh <path> <branch> [base]`: make a git worktree whose build starts warm. It checks out a branch that
  stands on origin or in this clone, and moves a local branch that lags behind origin up to it; a new branch starts from
  `base`, `origin/main` by default. It copies on write the `target` of cargo of the main checkout, or of the worktree of
  this clone whose commit stands nearest, so cargo builds only the crates of the workspace again. It sets
  `core.hooksPath` of the clone to `script/hooks` when no value stands, so that the hooks of each worktree print only
  what fails. Copy on write needs APFS, Btrfs or XFS; on
  another file system, the script makes a plain worktree. Remove a worktree with `git worktree remove --force <path>`,
  then `git branch -D <branch>`. The checkout at the root can stand behind `origin/main`, so read and change code in a
  worktree.
- `sh script/build-slot.sh <command> [argument...]`: run a command that builds, as `cargo` or
  `git commit` (its hooks run cargo and the tests), in one of the slots of builds that all the worktrees of the machine
  share, with at most 4 jobs of cargo. A slot is a folder in `/tmp` that holds the pid of its holder, and the slot of a
  holder that ended goes to the next build. `FURB_BUILD_SLOTS` sets the slots (one for each 12 GB of memory, at least
  1; `FURB_BUILD_MEM_GB` replaces the memory the machine reports), `FURB_BUILD_JOBS` the cap of jobs (4),
  `FURB_BUILD_WAIT` the seconds to wait for a slot (1200, then exit 75) and `FURB_BUILD_DIR` the folder. The workers of
  the conductor build only through it: with no cap, 28 rustc processes took 13.8 GB, and the machine ran out of memory.
- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings`: the format and the lints of
  the Rust.
- `cargo coverage`: the tests of the workspace with their coverage, which must be whole. It needs cargo-llvm-cov, which
  `cargo install cargo-llvm-cov --locked` installs. `cargo test --workspace` runs the tests with no measure, as a quick
  probe.
- `sh script/hooks/pre-commit run`: every guard of the commit hook, on the whole tree, each one the guard of furb for
  the same fault:
  - `stray`: no `*.rej`, `*.orig` or `*-E` file. `large-files`: no file that the change adds holds more than 500 KB.
  - `merge-conflict`, `trailing-whitespace`, `end-of-file` and `mixed-line-ending`: no marker of a merge conflict, no
    space or tab at the end of a line, one line end at the end of each text file, and no file that mixes CRLF and LF.
  - `toml`: each TOML file parses, with taplo. `yaml`: each YAML file parses with yq, with no key twice in one mapping.
  - `workflows`: each workflow parses and keeps its shape, with actionlint, which reads no shell and no python, so a
    machine and CI read the same.
  - `paths`: each path of the repository that a file of `script/` or of `.github/workflows/` names stands, as
    `sh script/paths.sh` says.
  - `rustwidth`: no comment line that the change adds to a Rust file goes past 100 characters, which rustfmt does not
    wrap, as `sh script/rustwidth.sh [base]` says. A commit reads the lines that it adds to `HEAD`, and a hand run
    the lines that the tree adds to the merge base with `origin/main`. The lines that main holds are no debt of a
    change: wrap them when you change their file.
  - `fmt`, `lock`, `clippy` and `coverage`: `cargo fmt --all --check`, `cargo metadata --locked`, which fails when
    `Cargo.lock` does not agree with a manifest, clippy with `--locked`, and `cargo coverage`.

  A commit checks the files that it stages, as the index holds them; the guards of the workflows, of the paths and of
  the width read the tree, as their tools do. `SKIP` names the guards that a run leaves out, with commas, as
  `SKIP=coverage`. The guards need `brew install actionlint taplo yq`, and the contract below needs
  `cargo install cargo-semver-checks --version 0.51.0 --locked`: the gates pin actionlint 1.7.12, taplo 0.10.0, yq
  4.54.2 and cargo-semver-checks 0.51.0. A `git commit` runs the hook, which runs the guards of the Rust only when the
  commit changes a file that the crates or their tests read, and `cargo coverage` takes minutes: give it a timeout in
  `bash` of twice the time that it took last. The hook `script/hooks/pre-commit`, which
  `git config core.hooksPath script/hooks` turns on, prints only what fails. The hook `script/hooks/pre-push` refuses
  each push that moves or deletes `main` of a remote: `main` changes only through the merge of a pull request,
  `gh pr merge`, which runs no hook here. A merge commit, which `git merge` makes or `git commit` ends after a conflict,
  runs the hook on each file that it changes against its first parent, as a commit does, through
  `script/hooks/pre-merge-commit` when no conflict stops it. Run the push as its own command after the commit, so that
  its result stands in the tail of that command. The gates run each guard on every file.
- `sh script/contract.sh [--base <tag>] [--since <ref>] [--title <title>]`: name each break of a public item of a crate
  against the last tag `v*`, with cargo-semver-checks, as the check `the contract` does. It fails on a break unless the
  title holds a `!` after the area, or the base that `--since` names holds the break already. With no tag it passes.
  It builds the documentation of each crate, so run it through `sh script/build-slot.sh`.
- `printf '%s\n' <paths> | sh script/scope.sh`, or `sh script/scope.sh --all`: say which jobs of the gates a change
  needs, as the job `the scope` does.
- `python3 script/title.py "<title>"`: check the title of a pull request, as the check `the title` does.
- `sh script/build-slot.sh cargo build -p arena-server`, then `target/debug/arena-server`: start the server locally. It
  listens for WebSockets on `127.0.0.1:7800`, the port `PORT` of `crates/arena-protocol`, or on the address that
  `--listen <address>` gives. It puts a pack of life on each spot of the map, or, with `--pickups air`, packs of life at
  random points of the air, or, with `--pickups doom`, packs of death there, so that a person can see each kind. It
  prints one line when it starts, one with the name of the player when a player joins or leaves, and one with the names
  of the player and of the room when a player enters a room, or creates one, with the settings of the room, one with the
  names of the creator, of the player and of the room when the creator of a room kicks a player, and one with the names
  of the creator and of the room and the new setting when the creator of a room changes its map, its mode or one of its
  limits, and it runs
  until you stop it: `kill <pid>` sends SIGTERM, and the server prints one line and exits with 0. Do not start it with
  `cargo run` through `script/build-slot.sh`: the slot would stay held for as long as the server runs, and the builds of
  the other worktrees would wait for it.
- To play locally with several players, a person starts the server as the line above says, with `--pickups air` or
  `--pickups doom` to see the packs in the air, then builds the client with `sh script/build-slot.sh cargo build -p
  arena-client` and starts `target/debug/arena-client` once for each player, each in a terminal of its own. Each client
  opens a window on its sign-in screen: the player types his name, from 1 to 12 letters from A to Z, small or capital,
  and sends it with Enter or the button LOGIN !. The client then plays on the server at `ws://127.0.0.1:7800`, or at the
  URL that `--server <url>` gives, under that name, and shows the lobby. The server refuses a name that a player of the
  server holds, with no regard to the case of its letters, and the screen shows that refusal until the player types
  another name. In the lobby, one player creates a room with "Create a new room", then START, and the others enter it
  with a click on its row, or with Quick Join, which enters a room with a free place, else a new one. Escape in a room
  opens the menu, whose "Exit to the lobby" takes a player back to the lobby. `--name <name>` signs in at once under
  that name and quick joins a room, as the gate `the window` does. A client on another machine needs a server that
  listens on its network, as `--listen 0.0.0.0:7800`. The title of each window says whether the client signs in,
  connects, stands in the lobby, creates a room or plays. A client that the server refuses, that finds no server, or
  that loses it, shows the sign-in screen again with the reason, and the player sends his name again. A player in a
  browser runs `sh script/web.sh serve` beside the server and opens `http://127.0.0.1:8000` in a tab for each player,
  beside the native clients or in their place: the page plays on the server at `ws://<the host of the page>:7800`, or at
  the URL that its parameter `server` gives, as `http://127.0.0.1:8000/?server=ws://10.0.0.2:7800`, and shows the same
  sign-in screen and lobby. Its parameter `name` signs in at once and quick joins a room, as `?name=Hello`. The title
  of the tab of the page says whether it signs in, connects, stands in the lobby, creates a room or plays, and the page
  shows no text over the canvas.
- `sh script/web.sh [serve | test]`: build the web client into `target/web`, with its page from
  `crates/arena-client/web/`, in a slot of `script/build-slot.sh`. With `serve`, the script then serves it on
  `http://127.0.0.1:8000`, or on the port that `PORT` gives, and opens no browser: the line above says how a person
  plays the page. With `test`, it runs the tests of `crates/arena-client/tests/` in place of the build, in a headless
  browser, through the driver that `CHROMEDRIVER` or `GECKODRIVER` names, else the one on the `PATH`. The tests draw on
  WebGL2, which Chrome gives with no GPU only through the options of `crates/arena-client/webdriver.json`, and the test
  of the socket of the page joins the server at `127.0.0.1:7800`, which must listen before they start. It needs the
  commands `wasm-bindgen` and `wasm-bindgen-test-runner` at the version of the crate in `Cargo.lock`, which
  `sh script/web.sh version` prints: install them with `cargo install wasm-bindgen-cli --version <version> --locked`.
  The lints of the web client are
  `cargo clippy -p arena-client --target wasm32-unknown-unknown --lib --bins --test browser -- -D warnings`.

## The gates and the releases

Every pull request and every push to `main` runs the gates in `.github/workflows/gates.yml`:

- `the scope` runs `script/scope.sh` on the paths that the change touches. A runner of macOS waits in a queue for
  minutes, so the jobs on macOS and on Windows run only when a path can behave in another way there: each path but
  prose, the tools of `script/`, `rustfmt.toml`, the files of the agents and the workflows that hold their own proof.
  A run by hand and the run of each night run every job.
- `the hooks` runs `sh script/hooks/pre-commit run` on Linux, with `SKIP=coverage`: every guard of the commit hook,
  with the width read against the base of a pull request.
- `the suite` runs `cargo coverage` on Linux, and `the crate on` runs clippy and `cargo coverage` on Windows and on
  macOS, each when the scope says that the change needs it.
- `the window` starts the server, runs the native client on a virtual display of Linux, Xvfb, signed in at once with
  `--name`, for 30 frames that it plays on that server, ends the server by its pid, and fails unless both exit with 0
  and the server printed the join of the client, since the coverage leaves out `crates/arena-client/src/main.rs`,
  which only moves the events of the window. Never run the client on this machine: its window takes the mouse and the
  keyboard of the owner. `the web` runs clippy on the web client, builds it with `script/web.sh`, starts the server,
  runs the tests of the browser in a headless Chrome with `script/web.sh test`, ends the server by its pid, and fails
  unless both exit with 0 and the server printed the join of the test. Each job runs when the scope says that the
  change needs the suite. No job opens the page of the web client.
- `the gates` stands for all the jobs, and a job that the scope skips passes there, so a ruleset of `main` requires
  this check alone, with `the title` and `the contract`.

`.github/workflows/titles.yml` runs `script/title.py` on the title of each pull request, at each change of the pull
request and at each edit of its title. `.github/workflows/contract.yml` runs `script/contract.sh` on each pull request
against the last tag and its base, at each change and at each edit of its title, so a break of a public item needs a
`!` in the title.

A release is one version of the workspace. `.github/workflows/release.yml` keeps the pull request of the next release
open on `main`, with `CHANGELOG.md` and the version in `Cargo.toml` and `Cargo.lock`, and
its job `daily` merges it each day when its gates and the gates of `main` passed. Below 1.0.0, a fix, a feat or a perf
raises the patch version and a breaking change the minor version, as `bump-patch-for-minor-pre-major` and
`bump-minor-pre-major` say. Only the owner raises the major version, with
`gh workflow run release.yml -f version=1.0.0`. The merge tags the release, and `.github/workflows/publish.yml` builds
the binaries of the workspace for Linux, macOS and Windows and attaches them to the release on GitHub. It publishes to
no registry, since each crate has `publish = false`. A pull request that changes what a release builds runs the same
build as a rehearsal, and attaches nothing. Each workflow uses the token of the workflow alone, and no secret.

`release-please-config.json` names each crate in the path by which it writes the version in `Cargo.lock`. A pull
request that adds a crate adds its name there, or the release leaves the old version of that crate in `Cargo.lock`.

## Prose

Write all prose in Simplified Technical English, for a general non-technical audience. The rules are ASD-STE100, at
<https://www.asd-ste100.org/>. They hold for a chat message, a commit message, a pull request, a review comment, a code
comment and a document.

Prose here uses no em dash and no en dash. A docstring is a document.

## Pull requests

Read `.github/pull_request_template.md` whole and apply it strictly.

It is the one home of the rules of a pull request: its scope, its title, which release-please reads, and its body. The
check `the title`, in `.github/workflows/titles.yml`, runs `script/title.py` on each title, at each change of the pull
request and at each edit of its title, and reads the types from their one home, the `changelog-sections` of
`release-please-config.json`.

## Comments

A comment says what the code cannot tell by itself. It is a disclaimer: the code does not behave as a reader would
assume, and one sentence spares them a debugging session. Documentation adds edges to symbols and enumerates the
invariants; a public item of a crate always gets it, because the developer of another crate reads it. The code, its
names, the module tree and `git log` say the rest.

A comment older than your change is not yours to remove. `TODO` and `FIXME` go with the change that completes the work
they name. Write for the reader a year out: state what is true, never what changed. Fill each line to the width that
the formatter of its language keeps, 100 columns in Rust and 120 in python and in prose, then wrap.
