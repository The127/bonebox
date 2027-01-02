import SwiftUI

/// Every component in one picture, for the style guide.
package struct Gallery: View {
    package init() {}

    package var body: some View {
        VStack(alignment: .leading, spacing: 26) {
            Notice("A notice says what is wrong and what you can do.") {
                Button("Connect") {}.buttonStyle(BigButton(.filled))
            }
            VStack(alignment: .leading, spacing: 26) {
                row("Toast") {
                    Toast("Something changed while you work", key: "⌘Z", action: "takes it back")
                }
                row("BigButton") {
                    Button("normal") {}.buttonStyle(BigButton())
                    Button("filled") {}.buttonStyle(BigButton(.filled))
                    Button("chosen") {}.buttonStyle(BigButton(.chosen))
                    Button("quiet") {}.buttonStyle(BigButton(.quiet))
                    Button("disabled") {}.buttonStyle(BigButton()).disabled(true)
                    Button("medium") {}.buttonStyle(BigButton(height: .medium))
                    Button("small") {}.buttonStyle(BigButton(height: .small))
                }
                row("RoundButton") {
                    ForEach(
                        [("repeat", RoundButton.Role.on), ("play.fill", .normal)], id: \.0
                    ) { symbol, role in
                        Button {
                        } label: {
                            Image(systemName: symbol)
                        }.buttonStyle(RoundButton(role))
                    }
                    Button {
                    } label: {
                        Image(systemName: "circle.fill")
                    }
                    .buttonStyle(RoundButton(.record))
                }
                row("OnOffButton") {
                    OnOffButton("Off", isOn: false, help: "") {}
                    OnOffButton("On", isOn: true, help: "") {}
                    SmallOnOffButton(.letter("M"), isOn: false, help: "") {}
                    SmallOnOffButton(.letter("S"), isOn: true, help: "") {}
                }
                row("ChoiceButton") {
                    Button("Rock") {}.buttonStyle(ChoiceButton(isUsed: true))
                    Button("March") {}.buttonStyle(ChoiceButton(isUsed: false))
                    Button("Toms") {}.buttonStyle(ChoiceButton(isUsed: false))
                }
                row("Segments") {
                    Segments([(1, "Song"), (2, "Play")], used: 1) { _ in }
                }
                row("TabButton") {
                    HStack(spacing: 22) {
                        TabButton("Sound", isUsed: true) {}
                        TabButton("Takes", isUsed: false) {}
                    }
                    .frame(height: 40)
                }
                row("NamedSlider") { NamedSlider("Volume", value: 6) { _ in }.frame(width: 380) }
                row("KeyHint") { KeyHint("Space") }
                row("AmpHead") {
                    AmpHead(
                        isOn: true, isChosen: false, isHeavy: true, dragged: "",
                        switchOn: { _ in }, choose: {}
                    ) {
                        CrossedBones().frame(width: 60, height: 40)
                    } dials: {
                        Dial("Bass", value: 5, isOnPlate: true) { _ in }
                        Dial("Mid", value: 3, isOnPlate: true) { _ in }
                    }
                }
                row("Stompbox") {
                    ForEach(GearArt.allCases.prefix(4), id: \.self) { box($0) }
                }
                row("") { ForEach(GearArt.allCases.suffix(3), id: \.self) { box($0) } }
                row("Text") {
                    Text("caption").font(.look(.caption))
                    Text("small").font(.look(.small))
                    Text("body").font(.look(.body))
                    Text("strong").font(.look(.body, isStrong: true))
                    Text("title").font(.look(.title))
                    Text("heading").font(.look(.heading))
                    Text("readout").font(.look(.readout))
                    Text("stage").font(.stage(44))
                }
            }
            .padding(.horizontal, 24)
            .padding(.bottom, 24)
        }
        .foregroundStyle(Look.ink)
        .frame(width: 900)
        .background(Look.panel)
    }

    private func box(_ art: GearArt) -> some View {
        Stompbox(
            "Name", kind: "Kind", art: art, isOn: art != .crypt, isChosen: art == .skull,
            dragged: "", switchOn: { _ in }, choose: {},
            dials: {
                Dial("Drive", value: 7) { _ in }
                Dial("Tone", value: 4) { _ in }
            })
    }

    private func row(_ name: String, @ViewBuilder content: () -> some View) -> some View {
        HStack(spacing: 12) {
            Text(name).font(.look(.small)).foregroundStyle(Look.soft)
                .frame(width: 110, alignment: .leading)
            content()
        }
    }
}
