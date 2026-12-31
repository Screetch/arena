# Changelog

Each release of arena is listed here, the newest first. release-please writes the entry of each release from the
titles of the pull requests that it holds, as [the template of a pull request](.github/pull_request_template.md) says.

## [0.9.0](https://github.com/Screetch/arena/compare/v0.8.0...v0.9.0) (2026-12-31)


### ⚠ BREAKING CHANGES

* **client:** Show a dark sign-in screen with a logo and a red button ([#149](https://github.com/Screetch/arena/issues/149))
* **client:** Show the image of each streak level to its killer ([#145](https://github.com/Screetch/arena/issues/145))
* **sim:** Count the streaks and send the level of each kill ([#143](https://github.com/Screetch/arena/issues/143))
* **client:** Draw the chat of a room and give it its keys ([#142](https://github.com/Screetch/arena/issues/142))
* **room:** Give each room a chat with an All and a Team channel ([#141](https://github.com/Screetch/arena/issues/141))
* **client:** Reflect each fighter in the ponds of Dusk Valley ([#140](https://github.com/Screetch/arena/issues/140))
* **client:** Draw the living scenery of Dusk Valley ([#139](https://github.com/Screetch/arena/issues/139))
* **client:** Draw the sky at dusk behind Dusk Valley ([#138](https://github.com/Screetch/arena/issues/138))
* **map:** Add Dusk Valley and draw the map of each room ([#137](https://github.com/Screetch/arena/issues/137))
* **client:** Show the limit of each mode and change it on the menu ([#136](https://github.com/Screetch/arena/issues/136))
* **room:** Add a limit of score and let the creator change limits ([#135](https://github.com/Screetch/arena/issues/135))
* **client:** Add a button of the team to the menu in modes of teams ([#134](https://github.com/Screetch/arena/issues/134))
* **sim:** Let a player ask the other team for his next rise ([#133](https://github.com/Screetch/arena/issues/133))
* **server:** Make a name hold only letters and refuse a name in use ([#130](https://github.com/Screetch/arena/issues/130))

### Features

* **client:** Add a button of the team to the menu in modes of teams ([#134](https://github.com/Screetch/arena/issues/134)) ([ddd9f6f](https://github.com/Screetch/arena/commit/ddd9f6fc389846d81f7b200e3a65c26cd382ae80))
* **client:** Draw each fighter, effect, pack and flag in finer cells ([#147](https://github.com/Screetch/arena/issues/147)) ([98a1ed3](https://github.com/Screetch/arena/commit/98a1ed32debd70c96db0b86055220f2e557b1178))
* **client:** Draw the chat of a room and give it its keys ([#142](https://github.com/Screetch/arena/issues/142)) ([b8cd639](https://github.com/Screetch/arena/commit/b8cd639841f298a7fc866dfda1016acaa41061f0))
* **client:** Draw the living scenery of Dusk Valley ([#139](https://github.com/Screetch/arena/issues/139)) ([3a2f09e](https://github.com/Screetch/arena/commit/3a2f09e16ac40ca5d688cd900c4aae3c2e1cb1a5))
* **client:** Draw the map and its backdrop in cells of 2 units ([#146](https://github.com/Screetch/arena/issues/146)) ([c090046](https://github.com/Screetch/arena/commit/c090046fd4a175d1ebd74b238907a2eb1b44a62c))
* **client:** Draw the sky at dusk behind Dusk Valley ([#138](https://github.com/Screetch/arena/issues/138)) ([1db39b6](https://github.com/Screetch/arena/commit/1db39b6972af1de5cca93f2af5eab4888e814fdf))
* **client:** Reflect each fighter in the ponds of Dusk Valley ([#140](https://github.com/Screetch/arena/issues/140)) ([ed0dd56](https://github.com/Screetch/arena/commit/ed0dd56652f6203948fd3aac488050dbe84abcd2))
* **client:** Show a dark sign-in screen with a logo and a red button ([#149](https://github.com/Screetch/arena/issues/149)) ([c2a4731](https://github.com/Screetch/arena/commit/c2a4731d27c95de7020aecc047c07869b890ee03))
* **client:** Show the image of each streak level to its killer ([#145](https://github.com/Screetch/arena/issues/145)) ([dc51e99](https://github.com/Screetch/arena/commit/dc51e99f35c3238ea2d1b0d7184c054222830f5f))
* **client:** Show the limit of each mode and change it on the menu ([#136](https://github.com/Screetch/arena/issues/136)) ([5531618](https://github.com/Screetch/arena/commit/5531618e25eebf5f0108a84693dc9954f006c6b9))
* **client:** Show the phrase of each streak to the whole room ([#144](https://github.com/Screetch/arena/issues/144)) ([6ddcd63](https://github.com/Screetch/arena/commit/6ddcd63c6e7b40ca02039ef398e41a3156449704))
* **client:** Write the living scenery in characters of 2 units ([#148](https://github.com/Screetch/arena/issues/148)) ([fdc80b9](https://github.com/Screetch/arena/commit/fdc80b9fa822ecd5a7997076417674467c32f683))
* **map:** Add Dusk Valley and draw the map of each room ([#137](https://github.com/Screetch/arena/issues/137)) ([10f40e1](https://github.com/Screetch/arena/commit/10f40e15cd2afe40d678f123306f1e63ac349929))
* **room:** Add a limit of score and let the creator change limits ([#135](https://github.com/Screetch/arena/issues/135)) ([cca9407](https://github.com/Screetch/arena/commit/cca9407a3e27eb8253a6305c0a1f56d0e759f1f1))
* **room:** Give each room a chat with an All and a Team channel ([#141](https://github.com/Screetch/arena/issues/141)) ([b0bf521](https://github.com/Screetch/arena/commit/b0bf521ce4254e69e10cb14b7d3f509cf9aeeb25))
* **server:** Make a name hold only letters and refuse a name in use ([#130](https://github.com/Screetch/arena/issues/130)) ([ffef509](https://github.com/Screetch/arena/commit/ffef5091eaf0586c1f6131abd8cb48975de6c0a2))
* **sim:** Count the streaks and send the level of each kill ([#143](https://github.com/Screetch/arena/issues/143)) ([ddc4ef6](https://github.com/Screetch/arena/commit/ddc4ef61d76e95653518617372fa90790860e012))
* **sim:** Let a player ask the other team for his next rise ([#133](https://github.com/Screetch/arena/issues/133)) ([089007d](https://github.com/Screetch/arena/commit/089007dc67f3f8af210a1bf14a809c0a7d0df01a))


### Fixes

* **client:** Show no state text over the canvas of the page ([#132](https://github.com/Screetch/arena/issues/132)) ([d0aef35](https://github.com/Screetch/arena/commit/d0aef357bf0585e387e4856b541cc89ad25887d2))

## [0.8.0](https://github.com/Screetch/arena/compare/v0.7.0...v0.8.0) (2026-12-05)


### ⚠ BREAKING CHANGES

* **client:** Show the teams face to face on the board of the scores ([#129](https://github.com/Screetch/arena/issues/129))

### Features

* **client:** Show the teams face to face on the board of the scores ([#129](https://github.com/Screetch/arena/issues/129)) ([ec6a6c0](https://github.com/Screetch/arena/commit/ec6a6c0ea64a8744e47064028dca3fa06fb25326))
* **client:** Show the time at the middle of the head of the scores ([#127](https://github.com/Screetch/arena/issues/127)) ([af16c26](https://github.com/Screetch/arena/commit/af16c26e37cdd238998abe082f13e6431ac103eb))

## [0.7.0](https://github.com/Screetch/arena/compare/v0.6.1...v0.7.0) (2026-12-04)


### ⚠ BREAKING CHANGES

* **client:** Show the line of the score and the notes of a round ([#125](https://github.com/Screetch/arena/issues/125))

### Features

* **client:** Show the line of the score and the notes of a round ([#125](https://github.com/Screetch/arena/issues/125)) ([822ebfc](https://github.com/Screetch/arena/commit/822ebfc03247dbc5a0be2e8b6bdb9a0d3573799b))

## [0.6.1](https://github.com/Screetch/arena/compare/v0.6.0...v0.6.1) (2026-12-03)


### Features

* **client:** Show the flags at their spots and on their carriers ([#123](https://github.com/Screetch/arena/issues/123)) ([95c5c9e](https://github.com/Screetch/arena/commit/95c5c9e27738ec1595a78081a20f54ad2cecf0c0))

## [0.6.0](https://github.com/Screetch/arena/compare/v0.5.0...v0.6.0) (2026-12-02)


### ⚠ BREAKING CHANGES

* **client:** Show the halo of the team under each fighter ([#122](https://github.com/Screetch/arena/issues/122))
* **client:** Show the teams and the pause of a round on the board ([#120](https://github.com/Screetch/arena/issues/120))
* **sim:** Take the role out of the entry of a player in a world ([#117](https://github.com/Screetch/arena/issues/117))
* **client:** Choose the five modes on the room screen and the menu ([#115](https://github.com/Screetch/arena/issues/115))
* **sim:** Take, carry and capture the flags of Capture The Flag ([#109](https://github.com/Screetch/arena/issues/109))
* **sim:** Change the class of a fighter at its next rise ([#107](https://github.com/Screetch/arena/issues/107))
* **sim:** Let each player enter a room as a spectator ([#106](https://github.com/Screetch/arena/issues/106))
* **sim:** Bring the rules of the modes in line with their design ([#105](https://github.com/Screetch/arena/issues/105))
* **sim:** End the round at a change of the map, not of the mode ([#104](https://github.com/Screetch/arena/issues/104))
* **sim:** Pause the game at the end of a round won ([#103](https://github.com/Screetch/arena/issues/103))
* **sim:** Keep a dead fighter down until the next round ([#102](https://github.com/Screetch/arena/issues/102))
* **sim:** Count the points of the teams in Team DeathMatch ([#101](https://github.com/Screetch/arena/issues/101))
* **sim:** Play the five modes of a room, with a blue and a red team ([#100](https://github.com/Screetch/arena/issues/100))
* **client:** Show the scores of a room under the button INFO ([#99](https://github.com/Screetch/arena/issues/99))
* **sim:** Count the deaths and the points of each fighter ([#98](https://github.com/Screetch/arena/issues/98))
* **client:** Let the quality of the graphics cut the work of a frame ([#94](https://github.com/Screetch/arena/issues/94))
* **client:** Show the figure of each class on its card on the menu ([#87](https://github.com/Screetch/arena/issues/87))
* **client:** Choose the class of the fighter on the menu ([#86](https://github.com/Screetch/arena/issues/86))
* **client:** Let the creator kick and change the room from the menu ([#85](https://github.com/Screetch/arena/issues/85))
* **client:** Open a menu with Escape in a room ([#84](https://github.com/Screetch/arena/issues/84))
* **server:** Let the creator of a room change its map and its mode ([#83](https://github.com/Screetch/arena/issues/83))
* **server:** Let the creator of a room kick a player ([#82](https://github.com/Screetch/arena/issues/82))
* **client:** Take the keys of a move by their place on the keyboard ([#81](https://github.com/Screetch/arena/issues/81))
* **server:** Tell each player of a room who plays in it ([#80](https://github.com/Screetch/arena/issues/80))
* **protocol:** Refuse a control character at the ends of a room name ([#73](https://github.com/Screetch/arena/issues/73))
* **client:** Show the screen that creates a room with its settings ([#72](https://github.com/Screetch/arena/issues/72))
* **sim:** End the round when a fighter reaches the limit of kills ([#71](https://github.com/Screetch/arena/issues/71))
* **server:** Create a room with the settings that its player gives ([#69](https://github.com/Screetch/arena/issues/69))
* **client:** Draw again only the changed parts of sign-in and names ([#65](https://github.com/Screetch/arena/issues/65))
* **client:** Draw again only the parts of the lobby that change ([#64](https://github.com/Screetch/arena/issues/64))
* **client:** Show the lobby after the sign-in screen ([#62](https://github.com/Screetch/arena/issues/62))
* **server:** Hold a lobby and rooms on the server ([#61](https://github.com/Screetch/arena/issues/61))
* **client:** Show a log of the fights at the top right of the view ([#57](https://github.com/Screetch/arena/issues/57))
* **client:** Show HIT! over the fighter whose shot strikes ([#56](https://github.com/Screetch/arena/issues/56))

### Features

* **client:** Choose the class of the fighter on the menu ([#86](https://github.com/Screetch/arena/issues/86)) ([aec51bc](https://github.com/Screetch/arena/commit/aec51bc076276ab042e8353c07b6169e3a229b15))
* **client:** Choose the five modes on the room screen and the menu ([#115](https://github.com/Screetch/arena/issues/115)) ([21162d2](https://github.com/Screetch/arena/commit/21162d21067389789224505e49b76d73d8df219c))
* **client:** Close the menu at the choice of a class ([#96](https://github.com/Screetch/arena/issues/96)) ([7252c7a](https://github.com/Screetch/arena/commit/7252c7afc568c779480a3acf05edb0c5a45793a9))
* **client:** Let the creator kick and change the room from the menu ([#85](https://github.com/Screetch/arena/issues/85)) ([ef49e5c](https://github.com/Screetch/arena/commit/ef49e5c1948cf411d956ff2652f6775cbd153318))
* **client:** Open a menu with Escape in a room ([#84](https://github.com/Screetch/arena/issues/84)) ([4f6f1fe](https://github.com/Screetch/arena/commit/4f6f1fee11c6739b5254e0e2fb8c93ab68f23431))
* **client:** Pick the spectator card with 0 on the menu ([#113](https://github.com/Screetch/arena/issues/113)) ([fff8d8d](https://github.com/Screetch/arena/commit/fff8d8d76c713e0c13631e120d29834e770c4400))
* **client:** Show a log of the fights at the top right of the view ([#57](https://github.com/Screetch/arena/issues/57)) ([9680ab5](https://github.com/Screetch/arena/commit/9680ab5ddeb4bdd76855c3adb898633a3f3868d7))
* **client:** Show HIT! at the step of the predicted strike ([#59](https://github.com/Screetch/arena/issues/59)) ([01de37f](https://github.com/Screetch/arena/commit/01de37f13cba43e426f2606dd9dd9aa670dd7b6a))
* **client:** Show HIT! over the fighter whose shot strikes ([#56](https://github.com/Screetch/arena/issues/56)) ([284e7c5](https://github.com/Screetch/arena/commit/284e7c546dde23a581395513c122d7b9cee18fc4))
* **client:** Show the figure of each class on its card on the menu ([#87](https://github.com/Screetch/arena/issues/87)) ([963551d](https://github.com/Screetch/arena/commit/963551d82061e8d0ee5b7bc78865af6dcbbe9fdb))
* **client:** Show the halo of the team under each fighter ([#122](https://github.com/Screetch/arena/issues/122)) ([98fd9b2](https://github.com/Screetch/arena/commit/98fd9b21183a34bf41a17413fa0de1703d44083d))
* **client:** Show the lobby after the sign-in screen ([#62](https://github.com/Screetch/arena/issues/62)) ([713100d](https://github.com/Screetch/arena/commit/713100d91c6de08e9324b50109303cfe402b5047))
* **client:** Show the map of each room in the list of the lobby ([#70](https://github.com/Screetch/arena/issues/70)) ([3e7be60](https://github.com/Screetch/arena/commit/3e7be60b72323f188c7af189d2650ee2f6f9bdce))
* **client:** Show the scores of a room under the button INFO ([#99](https://github.com/Screetch/arena/issues/99)) ([600e504](https://github.com/Screetch/arena/commit/600e50438e1e6770dcd9635a2a8816c9a8752e4e))
* **client:** Show the screen that creates a room with its settings ([#72](https://github.com/Screetch/arena/issues/72)) ([6203ead](https://github.com/Screetch/arena/commit/6203ead5c457001a742da49d3866c2554fe2faea))
* **client:** Show the teams and the pause of a round on the board ([#120](https://github.com/Screetch/arena/issues/120)) ([f53978d](https://github.com/Screetch/arena/commit/f53978d8083b0c4fbf5108c4f968934f736ff4d1))
* **client:** Take the keys of a move by their place on the keyboard ([#81](https://github.com/Screetch/arena/issues/81)) ([2f294b2](https://github.com/Screetch/arena/commit/2f294b230a6bf0bb6afb963fa698f4c8a99935ca))
* **server:** Create a room with the settings that its player gives ([#69](https://github.com/Screetch/arena/issues/69)) ([e1f6d01](https://github.com/Screetch/arena/commit/e1f6d01be9582fdec2faac1c22b0bfd35031aee5))
* **server:** Hold a lobby and rooms on the server ([#61](https://github.com/Screetch/arena/issues/61)) ([d83eee6](https://github.com/Screetch/arena/commit/d83eee674a997009ea5c5fcfc7e500a15cec74f7))
* **server:** Let the creator of a room change its map and its mode ([#83](https://github.com/Screetch/arena/issues/83)) ([f1ce505](https://github.com/Screetch/arena/commit/f1ce50543fdadbb5718a4b1cf9905a674724dbaf))
* **server:** Let the creator of a room kick a player ([#82](https://github.com/Screetch/arena/issues/82)) ([d343b22](https://github.com/Screetch/arena/commit/d343b223a3a48a8e38d9b5bb19019b050f4ec2ab))
* **server:** Tell each player of a room who plays in it ([#80](https://github.com/Screetch/arena/issues/80)) ([1cd6be2](https://github.com/Screetch/arena/commit/1cd6be2098433012fc8f44401c1f5261cbc460eb))
* **sim:** Change the class of a fighter at its next rise ([#107](https://github.com/Screetch/arena/issues/107)) ([47f9f94](https://github.com/Screetch/arena/commit/47f9f942e1e8d8f063dafeec57183fad99b57613))
* **sim:** Count the deaths and the points of each fighter ([#98](https://github.com/Screetch/arena/issues/98)) ([de80609](https://github.com/Screetch/arena/commit/de806098e4b75127e602d0a0d9b0cbe8637c0ff2))
* **sim:** Count the points of the teams in Team DeathMatch ([#101](https://github.com/Screetch/arena/issues/101)) ([6d1b129](https://github.com/Screetch/arena/commit/6d1b12955596b70480345fc3ffbe17a1a2c182b9))
* **sim:** End the round at a change of the map, not of the mode ([#104](https://github.com/Screetch/arena/issues/104)) ([75e6527](https://github.com/Screetch/arena/commit/75e65272098f3cbd3e56cb58c2f29387e3da931e))
* **sim:** End the round when a fighter reaches the limit of kills ([#71](https://github.com/Screetch/arena/issues/71)) ([892794e](https://github.com/Screetch/arena/commit/892794e7a9c05e01ace77e6ffdfafc09bd432bf2))
* **sim:** Keep a dead fighter down until the next round ([#102](https://github.com/Screetch/arena/issues/102)) ([e169c73](https://github.com/Screetch/arena/commit/e169c73e295896d5ed32d04c6f3a3bc5d519c7f9))
* **sim:** Let each player enter a room as a spectator ([#106](https://github.com/Screetch/arena/issues/106)) ([2bf2b05](https://github.com/Screetch/arena/commit/2bf2b0536de9272b0a88edeba82fcfaf8e700411))
* **sim:** Pause the game at the end of a round won ([#103](https://github.com/Screetch/arena/issues/103)) ([85744a2](https://github.com/Screetch/arena/commit/85744a2ed976920b92d48aefe03de633f4259872))
* **sim:** Play the five modes of a room, with a blue and a red team ([#100](https://github.com/Screetch/arena/issues/100)) ([273c560](https://github.com/Screetch/arena/commit/273c5607380df87d0a877cd24e4568d971949a83))
* **sim:** Take, carry and capture the flags of Capture The Flag ([#109](https://github.com/Screetch/arena/issues/109)) ([2dfb2cf](https://github.com/Screetch/arena/commit/2dfb2cf9878c6e66d2a135905fa9a647f454f5ba))


### Fixes

* **ci:** Retry apt-get in the gates after a network fault ([#77](https://github.com/Screetch/arena/issues/77)) ([b499f92](https://github.com/Screetch/arena/commit/b499f927f5309290720c48125e726a913bde2a59))
* **client:** Cover the socket tests the same way on each machine ([#89](https://github.com/Screetch/arena/issues/89)) ([e50e753](https://github.com/Screetch/arena/commit/e50e7532c77da76dfe65e2f60557ecc2c745972f))
* **client:** Log the lines of the first state of a room ([#97](https://github.com/Screetch/arena/issues/97)) ([43e83ba](https://github.com/Screetch/arena/commit/43e83bab71a47f1b8c5c128bf5b302c8b74ad374))
* **client:** Show no wheel at a rise and send no aim from a spectator ([#111](https://github.com/Screetch/arena/issues/111)) ([6fcc073](https://github.com/Screetch/arena/commit/6fcc0731e3ae76fdcae264534842cc4e62e6564e))
* **client:** Show the role of the fighter on the card of the menu ([#90](https://github.com/Screetch/arena/issues/90)) ([c3bd8c1](https://github.com/Screetch/arena/commit/c3bd8c10203157fe54e1258be983b92935623f99))
* **client:** Step the socket tests at the pace of the server ([#91](https://github.com/Screetch/arena/issues/91)) ([4fb0a95](https://github.com/Screetch/arena/commit/4fb0a957327238f0ef1bf2f0592ec5614b9ed2a7))
* **protocol:** Refuse a control character at the ends of a room name ([#73](https://github.com/Screetch/arena/issues/73)) ([d44db1e](https://github.com/Screetch/arena/commit/d44db1ee629626f77e72b6d4c23b169413f315a1))
* **sim:** Bring the rules of the modes in line with their design ([#105](https://github.com/Screetch/arena/issues/105)) ([d20b7b7](https://github.com/Screetch/arena/commit/d20b7b7b8f3da9c5ac4c81db2d39f18301b478a4))
* **sim:** Keep a fighter that is down on the pose of its death ([#95](https://github.com/Screetch/arena/issues/95)) ([488e624](https://github.com/Screetch/arena/commit/488e6248072d852e1a71df4b88d6bbd32e540557))
* **sim:** Place the packs of a new round at the step of its end ([#75](https://github.com/Screetch/arena/issues/75)) ([2ee96d6](https://github.com/Screetch/arena/commit/2ee96d6dbefff1bcec5ecfa805cbbacb4bf2440a))
* **sim:** Take the role out of the entry of a player in a world ([#117](https://github.com/Screetch/arena/issues/117)) ([1bd142c](https://github.com/Screetch/arena/commit/1bd142cda8422063b2d8c631605ddde2decfba9e))


### Performance

* **client:** Cut the parts of the screen that creates a room ([#79](https://github.com/Screetch/arena/issues/79)) ([33a2a46](https://github.com/Screetch/arena/commit/33a2a468772c83d5cbc6e08d8854aa8f0708a62f))
* **client:** Draw again only the changed parts of sign-in and names ([#65](https://github.com/Screetch/arena/issues/65)) ([286cabf](https://github.com/Screetch/arena/commit/286cabf33e8e4c2ae24b3c4d83315a064915b60d))
* **client:** Draw again only the parts of the lobby that change ([#64](https://github.com/Screetch/arena/issues/64)) ([656c8fa](https://github.com/Screetch/arena/commit/656c8fafa5b45e589e61c6342245ccac5f32214d))
* **client:** Draw each change of the lobby and sign-in in one frame ([#68](https://github.com/Screetch/arena/issues/68)) ([df7e12c](https://github.com/Screetch/arena/commit/df7e12c5d2df170cbea545bc61b0647c2c31df02))
* **client:** Draw each event of the menu in the next frame ([#92](https://github.com/Screetch/arena/issues/92)) ([9e47e61](https://github.com/Screetch/arena/commit/9e47e616bc6110f654f6ba0c802a555b5575db95))
* **client:** Let the quality of the graphics cut the work of a frame ([#94](https://github.com/Screetch/arena/issues/94)) ([fbdeb03](https://github.com/Screetch/arena/commit/fbdeb0340d659e5ad889c92c2a1ec21668aae670))
* **client:** Measure a stroke only at the pixels near its line ([#78](https://github.com/Screetch/arena/issues/78)) ([0651d33](https://github.com/Screetch/arena/commit/0651d336d489c80c048c91c163c83630b0d3544b))
* **client:** Measure only the edge pixels of each mark of a picture ([#63](https://github.com/Screetch/arena/issues/63)) ([0bfe33a](https://github.com/Screetch/arena/commit/0bfe33a40c871933fcf21d26b371f37bdce4a6a5))

## [0.5.0](https://github.com/Screetch/arena/compare/v0.4.0...v0.5.0) (2026-11-24)


### ⚠ BREAKING CHANGES

* **client:** Keep the shape of the letters of the death screen ([#54](https://github.com/Screetch/arena/issues/54))
* **sim:** Show each stun as a knockout and hold the shots of a sweep ([#53](https://github.com/Screetch/arena/issues/53))
* **client:** Show a dead player the name of his killer ([#50](https://github.com/Screetch/arena/issues/50))
* **sim:** Put a fighter down at 0 life and raise it after 100 steps ([#49](https://github.com/Screetch/arena/issues/49))
* **client:** Show a red veil when a shot wounds the player ([#48](https://github.com/Screetch/arena/issues/48))
* **sim:** Name the fighter that each hit of a shot wounds ([#47](https://github.com/Screetch/arena/issues/47))
* **client:** Say the name of each fighter that takes a doom ([#44](https://github.com/Screetch/arena/issues/44))
* **sim:** Put packs of life and of death on the map ([#43](https://github.com/Screetch/arena/issues/43))

### Features

* **client:** Say the name of each fighter that takes a doom ([#44](https://github.com/Screetch/arena/issues/44)) ([92064ea](https://github.com/Screetch/arena/commit/92064ea0fda3cc15e5283d17575dbb36eb2b5561))
* **client:** Show a dead player the name of his killer ([#50](https://github.com/Screetch/arena/issues/50)) ([d3a6f7a](https://github.com/Screetch/arena/commit/d3a6f7a6c7cda1ab5b7100a0186fd890e650fa9c))
* **client:** Show a red veil when a shot wounds the player ([#48](https://github.com/Screetch/arena/issues/48)) ([eb114cb](https://github.com/Screetch/arena/commit/eb114cb9050492edc515c05bfd14bac5b7665d23))
* **client:** Show what the player starts at the step of his key ([#55](https://github.com/Screetch/arena/issues/55)) ([c82d689](https://github.com/Screetch/arena/commit/c82d68988af5ab3abada8569009d8ec8739581bb))
* **sim:** Name the fighter that each hit of a shot wounds ([#47](https://github.com/Screetch/arena/issues/47)) ([1bdbd30](https://github.com/Screetch/arena/commit/1bdbd3052f5f9f9f4e92495cb509046a478782e0))
* **sim:** Put a fighter down at 0 life and raise it after 100 steps ([#49](https://github.com/Screetch/arena/issues/49)) ([82d3910](https://github.com/Screetch/arena/commit/82d39105577a07401aa81bb1b9f1ec1739cfd472))
* **sim:** Put packs of life and of death on the map ([#43](https://github.com/Screetch/arena/issues/43)) ([c5d9e51](https://github.com/Screetch/arena/commit/c5d9e510feeec5ab2430ca5bcde21a3a31a9e116))


### Fixes

* **client:** Keep the shape of the letters of the death screen ([#54](https://github.com/Screetch/arena/issues/54)) ([71f7e4a](https://github.com/Screetch/arena/commit/71f7e4a1b467cd1c37fe5facf92f34ac6975878d))
* **server:** Keep a player in the game while his window does not show ([#52](https://github.com/Screetch/arena/issues/52)) ([74eb9ac](https://github.com/Screetch/arena/commit/74eb9ac88dd29661f6b17fe2b4ba496be0fc8352))
* **sim:** Show each stun as a knockout and hold the shots of a sweep ([#53](https://github.com/Screetch/arena/issues/53)) ([aab5933](https://github.com/Screetch/arena/commit/aab59330f8899110912c39a5920ea51321b8272d))

## [0.4.0](https://github.com/Screetch/arena/compare/v0.3.0...v0.4.0) (2026-11-22)


### ⚠ BREAKING CHANGES

* **client:** Keep a long reason inside the sign-in box ([#42](https://github.com/Screetch/arena/issues/42))
* **client:** Draw the life bar and the pointer of the game ([#40](https://github.com/Screetch/arena/issues/40))
* **client:** Open on a sign-in screen and name each fighter ([#39](https://github.com/Screetch/arena/issues/39))
* **sim:** Hurt the fighters that the shots touch ([#35](https://github.com/Screetch/arena/issues/35))

### Features

* **client:** Draw the life bar and the pointer of the game ([#40](https://github.com/Screetch/arena/issues/40)) ([4eb1314](https://github.com/Screetch/arena/commit/4eb131406036c4a2a9635d51ccd2077818846259))
* **client:** Open on a sign-in screen and name each fighter ([#39](https://github.com/Screetch/arena/issues/39)) ([8da1624](https://github.com/Screetch/arena/commit/8da16247a69e9131fd381bb640b1cee7a64f4455))
* **client:** Show the life of each fighter over its head ([#36](https://github.com/Screetch/arena/issues/36)) ([77ab105](https://github.com/Screetch/arena/commit/77ab105ec9b5e806269190bfd8bc270f0d34824c))
* **sim:** Hurt the fighters that the shots touch ([#35](https://github.com/Screetch/arena/issues/35)) ([f37021c](https://github.com/Screetch/arena/commit/f37021c74b356e5a74d0859f7cc6f8cd2dd735fc))


### Fixes

* **client:** Keep a long reason inside the sign-in box ([#42](https://github.com/Screetch/arena/issues/42)) ([ee60419](https://github.com/Screetch/arena/commit/ee604192d66b4813fa434663b6b18f0fbda433ee))

## [0.3.0](https://github.com/Screetch/arena/compare/v0.2.0...v0.3.0) (2026-11-21)


### ⚠ BREAKING CHANGES

* **client:** Play the native client on the server ([#31](https://github.com/Screetch/arena/issues/31))
* **sim:** Run many fighters in one world from their intents ([#27](https://github.com/Screetch/arena/issues/27))

### Features

* **client:** Play the native client on the server ([#31](https://github.com/Screetch/arena/issues/31)) ([e44f582](https://github.com/Screetch/arena/commit/e44f5822776d6e34cee73e8b11fc385265f2e847))
* **client:** Play the web client on the server ([#32](https://github.com/Screetch/arena/issues/32)) ([b7bb3a8](https://github.com/Screetch/arena/commit/b7bb3a8570155629e93c1566c8b57e0c5500c859))
* **protocol:** Add the messages between a client and the server ([#29](https://github.com/Screetch/arena/issues/29)) ([283ff4b](https://github.com/Screetch/arena/commit/283ff4b52861f2539ed581fb0d3fd9652de69c9c))
* **server:** Run one game for all the players that connect ([#30](https://github.com/Screetch/arena/issues/30)) ([4309366](https://github.com/Screetch/arena/commit/430936628b49697326172f679e329a5b11821912))
* **sim:** Run many fighters in one world from their intents ([#27](https://github.com/Screetch/arena/issues/27)) ([184c518](https://github.com/Screetch/arena/commit/184c518449e84c36dbd4a99858f38e6600a70c13))

## [0.2.0](https://github.com/Screetch/arena/compare/v0.1.0...v0.2.0) (2026-11-20)


### ⚠ BREAKING CHANGES

* **client:** Play the figure on the first map with keys and mouse ([#23](https://github.com/Screetch/arena/issues/23))
* **client:** Measure the figure and its effects into characters ([#22](https://github.com/Screetch/arena/issues/22))

### Features

* **client:** Measure the figure and its effects into characters ([#22](https://github.com/Screetch/arena/issues/22)) ([37694fa](https://github.com/Screetch/arena/commit/37694fa445719db41b5714afff5095bac96b7fd5))
* **client:** Play the figure on the first map with keys and mouse ([#23](https://github.com/Screetch/arena/issues/23)) ([84e100e](https://github.com/Screetch/arena/commit/84e100e519c7bf2e65d804ccbdb82d5781491fd7))
* **sim:** Move a fighter, its shots and the drops on the map ([#21](https://github.com/Screetch/arena/issues/21)) ([33bc41c](https://github.com/Screetch/arena/commit/33bc41c138098cd36d5cf6ed5f7ee746690d2aa3))
* **sim:** Play the clips of the figure and of its effects ([#19](https://github.com/Screetch/arena/issues/19)) ([9c04b2e](https://github.com/Screetch/arena/commit/9c04b2e00a5bc3a09a27d29a3e980d85c4f701ef))

## 0.1.0 (2026-11-18)


### Features

* **client:** Choose the character of each cell of the map ([#2](https://github.com/Screetch/arena/issues/2)) ([616885d](https://github.com/Screetch/arena/commit/616885d407c8e1ab7663861deca89d7dee93b88c))
* **client:** Draw the tiles of the map with a font of the system ([#4](https://github.com/Screetch/arena/issues/4)) ([cd984b9](https://github.com/Screetch/arena/commit/cd984b9bab336500f2392dd81845310b2baa699c))
* **client:** Run the client in a browser, built for WebAssembly ([#9](https://github.com/Screetch/arena/issues/9)) ([fad85e4](https://github.com/Screetch/arena/commit/fad85e4287830f5628a0fc5c88e0db941d93fedc))
* **client:** Show the map in a window and move it with the keys ([#5](https://github.com/Screetch/arena/issues/5)) ([0cc23c5](https://github.com/Screetch/arena/commit/0cc23c559cbfa9809d743538a02ff2133670b2c6))
* **sim:** Add the first map of the world ([#1](https://github.com/Screetch/arena/issues/1)) ([043dc17](https://github.com/Screetch/arena/commit/043dc17a43f6a84ca55df81a05b3eb486f4a111c))


### Performance

* **client:** Measure the glyphs of a tile once for each zoom ([#8](https://github.com/Screetch/arena/issues/8)) ([c130cb2](https://github.com/Screetch/arena/commit/c130cb215cf697882f9e5c8501b808e9c63a7607))
