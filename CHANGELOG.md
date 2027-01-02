# Changelog

## [0.5.0](https://github.com/The127/bonebox/compare/v0.4.0...v0.5.0) (2027-01-02)


### Features

* **app:** a piano roll, where you add, move and change single midi notes ([a7ad0a6](https://github.com/The127/bonebox/commit/a7ad0a6ba962f620bb8c279ea31212ad9d0fd64f))
* **app:** go to another track in the piano roll, with its button or a double right-click on its notes ([ea3edbc](https://github.com/The127/bonebox/commit/ea3edbcbd17d1d61b9bb08e344b585a118ec6b1e))
* **app:** paste goes on right behind the copied notes, and split turns quarter notes into 8th notes ([b6d9226](https://github.com/The127/bonebox/commit/b6d9226f640bcc17280641ea3596ad171e088e6f))
* **app:** the piano roll shows and says what you can do, with buttons to select, copy and paste notes ([05e47c0](https://github.com/The127/bonebox/commit/05e47c08193cf5523a4249610940069f25e6a415))
* **studio:** single notes can be added, moved, changed and quantized ([0ba28d1](https://github.com/The127/bonebox/commit/0ba28d1cfb82eec50eb7999d4a7da5e0dfdd99e2))


### Bug Fixes

* **app:** another song follows the playhead again, also if you scrolled away in the last one ([b591eac](https://github.com/The127/bonebox/commit/b591eac29196448665cb020d8e24976dbe249f2a))
* **app:** the button to follow the playhead goes away when the song ends ([e2fb1d2](https://github.com/The127/bonebox/commit/e2fb1d29e068cdf8c8570cd6af87d95cc7746254))
* **app:** the message about an ai edit floats at the bottom, so nothing moves below your mouse ([da687c4](https://github.com/The127/bonebox/commit/da687c4f8830d22ce09859f24418c34aa2080979))
* **app:** the tapped tempo no longer replaces what you set with plus and minus, or type, right after it ([e52e144](https://github.com/The127/bonebox/commit/e52e144ae85cf087c6474fbcbc5eb51e50f5d111))

## [0.4.0](https://github.com/The127/bonebox/compare/v0.3.0...v0.4.0) (2027-01-01)


### Features

* **app:** lyrics belong to a voice, stand below its notes and find them much better ([e029cc5](https://github.com/The127/bonebox/commit/e029cc594623dd3c69ce3537c26e59df47942e3c))
* **app:** lyrics in perform, with every word on its notes ([a8f82cc](https://github.com/The127/bonebox/commit/a8f82cca317f9ec76782ff22a7388925b896c547))
* **app:** scroll through the lyrics in perform, and click a line to go there ([315bd16](https://github.com/The127/bonebox/commit/315bd1616268627c1895ff90ab7bcb757572c946))
* **app:** the lyrics can have the whole window, with all lines and their notes ([429f567](https://github.com/The127/bonebox/commit/429f567b9997a5458f883498130d4b5443ae43fc))
* **mcp:** ai tools can add a track with its effects and drum patterns in one step ([ff16c29](https://github.com/The127/bonebox/commit/ff16c296298b5b9368a6f0d4d9e5293385e894ba))
* **mcp:** ai tools can copy bars, like for a second chorus ([c7e229e](https://github.com/The127/bonebox/commit/c7e229e7680ee0c5ade3691e0cdff29c09507855))
* **mcp:** ai tools can measure how loud every section is at once ([4b13f40](https://github.com/The127/bonebox/commit/4b13f400ef5a3574286dbac57ea901bfb8450839))
* **mcp:** ai tools can rename the song ([ec18bc0](https://github.com/The127/bonebox/commit/ec18bc0c891b97c1c02b6f100bc46315c85bc220))
* **mcp:** ai tools can write a whole drum beat at once ([116fbe8](https://github.com/The127/bonebox/commit/116fbe8cb442a7cc95ec047d10de1b5b4e29c486))
* **mcp:** ai tools know what the knobs of the effects do in seconds, hertz and decibels ([dd6ca6c](https://github.com/The127/bonebox/commit/dd6ca6c471970af7b0086a562e29fecb43b2fb4f))
* **studio:** a song has lyrics, which find the notes of the singer by themselves ([0c968c6](https://github.com/The127/bonebox/commit/0c968c6a64ac589cb749581dec0d6da0acf59304))


### Bug Fixes

* **app:** a click on a section no longer hits a line of the lyrics that scrolled out of view ([3cef3b1](https://github.com/The127/bonebox/commit/3cef3b1c9b4e8142177febf46ccb8561ed038742))
* **app:** the open text of the lyrics shows changes by undo and ai tools, and doesn't overwrite them ([cc4acbb](https://github.com/The127/bonebox/commit/cc4acbbec6ec830984808fe2e971d4722f7dfd84))
* **app:** you can see that there are more tracks below ([ab07846](https://github.com/The127/bonebox/commit/ab078461503cedc453ce2f84e1012c136bdb8738))
* **engine:** a song crackles less when the mac is busy and no audio interface is connected ([3e5945b](https://github.com/The127/bonebox/commit/3e5945b8c527cc8f42bdd712d97e0317d97bffc3))
* **mcp:** an ai tool notices that it needs to connect again after an update ([4cc4818](https://github.com/The127/bonebox/commit/4cc4818354f15c2bab08d24e514fe3d3323c9102))
* **studio:** a line of the lyrics can start before its section, where somebody put it ([974005b](https://github.com/The127/bonebox/commit/974005b6e7122afcc948df57145a421e1279aaab))
* **studio:** new drums also play under the notes that the same edit adds ([1140a3b](https://github.com/The127/bonebox/commit/1140a3bee00e43099162109032b8680a020ed2ba))

## [0.3.0](https://github.com/The127/bonebox/compare/v0.2.0...v0.3.0) (2027-01-01)


### Features

* **app:** a menu item allows ai tools, and the window tells what they changed ([0afe136](https://github.com/The127/bonebox/commit/0afe136884761f5839482c198d3d152f09206c08))
* **mcp:** ai tools can add a track that starts quietly ([18edb62](https://github.com/The127/bonebox/commit/18edb62fb8912a64932dfa2bf2f6fc15fcc0d678))
* **mcp:** ai tools can add and remove section markers ([64e2b42](https://github.com/The127/bonebox/commit/64e2b424a8f555606c0d0240031ec5fa8839a939))
* **mcp:** ai tools can measure how loud each track is ([6fb0155](https://github.com/The127/bonebox/commit/6fb015593ab033fa6433fffe6f9c74ba91d89316))
* **mcp:** ai tools can read and write midi notes, and add tracks ([2ad1a49](https://github.com/The127/bonebox/commit/2ad1a49a0c78d9ec931849751e87b7615a058112))
* **mcp:** ai tools can take a snapshot before a big change ([fb7292d](https://github.com/The127/bonebox/commit/fb7292d4f575cac84128d3fa63a855631ed6df65))
* **mcp:** ai tools can tune, rename and remove tracks ([605c625](https://github.com/The127/bonebox/commit/605c625737f4fa3402f10a68fc9347f50808bf9f))
* **mcp:** claude code and other ai tools can work on the open song with you ([e076e0c](https://github.com/The127/bonebox/commit/e076e0cb30d3e4bebd1bc13bb2706e0dd9fd1c55))
* **remote:** other programs on the mac can read and edit the open song over a socket ([d94e17e](https://github.com/The127/bonebox/commit/d94e17e87b594b3a173bdd55ba5afddad01c3b05))
* **studio:** a short overview of the open song for ai tools ([4801290](https://github.com/The127/bonebox/commit/4801290c39d4e72c4363c6b2838c47add20429ec))
* **studio:** an edit can also change drums, takes and the names of sections ([796951b](https://github.com/The127/bonebox/commit/796951b024b6e89dac88e1a05d25f8ff89331863))
* **studio:** an edit can move the midi notes of some bars, like for a key change ([7aaa297](https://github.com/The127/bonebox/commit/7aaa297d2de444086760308614ce818bfa9e806d))
* **studio:** an edit can only turn up the volume and the gain by 2 ([61077da](https://github.com/The127/bonebox/commit/61077da15498eed9312e30512b2dfa42d79502ea))
* **studio:** many changes to the sound can be made at once, as one step to undo ([5cc7eb7](https://github.com/The127/bonebox/commit/5cc7eb7a130b7c9990f3626239d44d02b3db1ca4))
* **studio:** undo also brings back the volume, the knobs of effects and the tuning ([63e7897](https://github.com/The127/bonebox/commit/63e7897371cc689ca274c71ba52497285f3bf7ac))


### Bug Fixes

* **studio:** an edit can't put a drum pattern so far away that the memory runs out ([a12ccf7](https://github.com/The127/bonebox/commit/a12ccf7a00cb245cd27f1cc01fa77667c161155d))
* **studio:** an empty track measures as silent ([3c965b0](https://github.com/The127/bonebox/commit/3c965b04b8fecd9ee56ab718da9165e63b537537))

## [0.2.0](https://github.com/The127/bonebox/compare/v0.1.0...v0.2.0) (2027-01-01)


### Features

* **app:** a demo song that shows the effects, sections and tabs ([017a0ad](https://github.com/The127/bonebox/commit/017a0ad69e6a4d17ad519a240c89a0512c747df5))
* **app:** a light theme that follows the system, also for the documentation ([50eabbb](https://github.com/The127/bonebox/commit/50eabbb7444573357392b0dce0fe22ce52a0f249))
* **app:** an effects tab with pedals and amps that look like the real thing ([3eb057c](https://github.com/The127/bonebox/commit/3eb057c130e7d8d1c9962ff5df3f2b46f14beea7))
* **app:** call the slider distortion for guitar and bass ([6309a17](https://github.com/The127/bonebox/commit/6309a17ec9a9f6aa2327474448bda3fc3ccba309))
* **app:** notes in perform reach the line when you hear them, and you can move them ([316f954](https://github.com/The127/bonebox/commit/316f954c84032342b3c41ef14b6705b931be2564))
* **app:** play, edit and record keys without an audio interface ([88b8f04](https://github.com/The127/bonebox/commit/88b8f04c390a9cbdbb8822cbcfcbb52603e65825))
* **app:** put the button for a new section where you look for it ([2a0262f](https://github.com/The127/bonebox/commit/2a0262f02b7555fc7942f6f92bd99ac78b9c61ca))
* **app:** the view holds on to the playhead like a magnet ([8637b3b](https://github.com/The127/bonebox/commit/8637b3bc7654c7dc6ec7930126a24bbeceb95aed))
* **engine:** distortion hardly changes the volume of new guitar and bass tracks ([9e55ffd](https://github.com/The127/bonebox/commit/9e55ffd698af447c2d74fcb53cf2bfb7331ccdd8))
* name everything like in other daws, and add a metronome button ([6b154f6](https://github.com/The127/bonebox/commit/6b154f61934be5a3e8880a61da66462e49f9e6f8))
* **notes:** guitar tabs pick the strings that real guitarists pick ([153b8fa](https://github.com/The127/bonebox/commit/153b8faf4b4ab8c048698849c85b4b27cda6c0ac))
* snapshots of a song to come back to ([5b3948c](https://github.com/The127/bonebox/commit/5b3948c3b5ac5f5a6c5d821164c5b559a27e2341))
* **studio:** a chain of effects on every track, and the boneshaker, an amp captured from a real one ([45fe159](https://github.com/The127/bonebox/commit/45fe159873978bf79fed724bb7ad1c002bb20586))
* **studio:** connect an audio interface by itself when it's plugged in later ([8850760](https://github.com/The127/bonebox/commit/885076002e4b5b88c78b60b7daff17a19275e282))


### Bug Fixes

* **app:** no more stutter while you move a slider ([4b8636d](https://github.com/The127/bonebox/commit/4b8636d085481e9f83a4f505dfaada78d9a48d8c))
* **app:** notes and the playhead move evenly instead of shaking a little ([48d3b2c](https://github.com/The127/bonebox/commit/48d3b2cb6ae70d2082490c4325f488c788fcd876))
* **app:** notes in perform glide smoothly, because they are drawn only once ([5be6632](https://github.com/The127/bonebox/commit/5be6632d20cb78eae1c6d96721a94eb1e532759c))
* **app:** open menus don't flicker, and an idle window isn't drawn again all the time ([b9d1d38](https://github.com/The127/bonebox/commit/b9d1d38674238415223bd0dcccafc5ebc8e9d96f))
* play midi guitars as loud as the rest, and stop at the end of the song ([2c95dd1](https://github.com/The127/bonebox/commit/2c95dd1ff372a9a3daef68bb52c8c6e693659b88))

## 0.1.0 (2026-12-31)


### Features

* a song file that can grow, with backups and nothing unknown lost ([784bb45](https://github.com/The127/bonebox/commit/784bb4507dd2d0a3cc2434e7783f71a1afa6c609))
* **app:** an icon, a sound wave made of bones ([0b9392e](https://github.com/The127/bonebox/commit/0b9392ec8379727f2df9b119ba0d6ce76e3a644d))
* **app:** open the documentation from the help menu and the about window ([0020115](https://github.com/The127/bonebox/commit/0020115668de7c2b0b352cd99913ff0c37cc6d6a))
* **app:** show the licenses of everything in the app ([6941153](https://github.com/The127/bonebox/commit/6941153acf4c277a024509a4acc6c48684daaf68))
* **app:** type or tap the speed, and rest all keys while typing ([9a7cb96](https://github.com/The127/bonebox/commit/9a7cb966472daf9b5340a7b989d5b8c68d1b8e9c))
* export songs and single tracks as mp3, wav, flac and m4a ([c841b06](https://github.com/The127/bonebox/commit/c841b065024a6fffee71d4c79f212c53a7d7a904))
* import songs from midi, and play along to notes and tabs ([9bcb5ee](https://github.com/The127/bonebox/commit/9bcb5eed6687d0e2e6a3403c9e9c3bb15e60849a))
* one calm window with the rooms song and play, sections and a fixed track panel ([5035dde](https://github.com/The127/bonebox/commit/5035ddebb21e6d0efa09610874564d0825e2d96f))
* play and record keys with the letters of the computer's keyboard ([856730d](https://github.com/The127/bonebox/commit/856730dd860cba537c4318f25f89d8fd95717783))
* play drums from a step grid with kits and your own samples ([37aae6d](https://github.com/The127/bonebox/commit/37aae6d0b23bc47d300e61685bbfba9b3637510a))
* play the guitar through a simple amp ([08949e2](https://github.com/The127/bonebox/commit/08949e2c9685667800e77891001c2cbf16d2583c))
* record several tracks, each with its own sound ([1dc4110](https://github.com/The127/bonebox/commit/1dc4110a4ab0c0eea273019864a8049f72c56ef2))
* record takes, keep what was played and tune ([b802a58](https://github.com/The127/bonebox/commit/b802a58276d5a6a75fc15c0dd2feb390f1c500f9))
* set markers and jump to them ([1e3ab57](https://github.com/The127/bonebox/commit/1e3ab57232950d5f26325153b80ac6de0ddea1f7))
* smarter tabs, sheet music, highlight and a view that follows the song ([527cb39](https://github.com/The127/bonebox/commit/527cb39b1d0161f47c4cc31ae677ec6256e19b47))
* tune by instrument and show levels like an engineer ([c0d12b2](https://github.com/The127/bonebox/commit/c0d12b220fb01197045031a1b2b4513b51baa12d))


### Bug Fixes

* **app:** show the whole hint about the speed ([b549180](https://github.com/The127/bonebox/commit/b549180355f74da42c57b0cc5248961a0ab2051d))
* build the mp3 encoder for macos 26.0 too, and not only for the newest one ([5398596](https://github.com/The127/bonebox/commit/5398596b22fc36bdfef2749b9aa960feb2583983))
* **engine:** tell the new place in the song right after a jump ([61bb4e6](https://github.com/The127/bonebox/commit/61bb4e614244c8e1abb5d3ebe3462dd523530dfb))
* never use the synthesizer of macos from two threads, which crashed ([efda311](https://github.com/The127/bonebox/commit/efda311f8bc7e33d6aa03ef2ec83f29c316a7f38))
* play every sound equally loud, so nobody has to overload the interface ([0176d4f](https://github.com/The127/bonebox/commit/0176d4f5d45ce031475602070416a7a5443d3f25))
* **studio:** go on playing when the playhead moves ([633e1d4](https://github.com/The127/bonebox/commit/633e1d4b6125705527ac268f74c3d1efcfcc9463))
* **studio:** wait longer for the last notes of a take ([798df11](https://github.com/The127/bonebox/commit/798df1130b64f22ac8d6ee3d7c055480a11d7d93))
