# Changelog

Each release of arena is listed here, the newest first. release-please writes the entry of each release from the
titles of the pull requests that it holds, as [the template of a pull request](.github/pull_request_template.md) says.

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
