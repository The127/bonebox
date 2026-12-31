import BoneboxLook
import SwiftUI

/// What the sound of a track goes through, from left to right.
struct EffectsTab: View {
    let model: AppModel
    let track: Status.Track

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 10) {
                ForEach(Array(track.effects.enumerated()), id: \.element.id) { place, effect in
                    device(effect)
                        .dropDestination(for: String.self) { dropped, _ in
                            guard let id = dropped.first.flatMap(EffectsTab.effect(in:)) else {
                                return false
                            }
                            model.move(effect: id, to: place)
                            return true
                        }
                        .accessibilityElement(children: .contain)
                        .accessibilityAction(named: "Move left") {
                            if place > 0 { model.move(effect: effect.id, to: place - 1) }
                        }
                        .accessibilityAction(named: "Move right") {
                            model.move(effect: effect.id, to: place + 1)
                        }
                }
                AddEffectButton(model: model)
            }
        }
        .scrollIndicators(.never)
    }

    @ViewBuilder private func device(_ effect: Status.Effect) -> some View {
        let isChosen = effect.id == model.effect?.id
        let dragged = "bonebox effect \(effect.id)"
        let switchOn = { (on: Bool) in model.send(.setEffectOn(track: track.id, effect.id, on)) }
        let choose = { model.choose(effect: effect.id) }
        if let art = effect.kind.art {
            Stompbox(
                effect.name(on: track), kind: effect.kind.term(on: track), art: art,
                isOn: effect.isOn, isChosen: isChosen, dragged: dragged, switchOn: switchOn,
                choose: choose
            ) { dials(of: effect) }
        } else {
            AmpHead(
                isOn: effect.isOn, isChosen: isChosen, isHeavy: track.amp == .boneshaker1,
                dragged: dragged, switchOn: switchOn, choose: choose
            ) {
                AmpLogo(model: model, track: track)
            } dials: {
                AmpDials(model: model, track: track)
                dials(of: effect)
            }
        }
    }

    private func dials(of effect: Status.Effect) -> some View {
        ForEach(effect.knobs, id: \.name) { knob in
            KnobDial(model: model, track: track.id, effect: effect, name: knob.name)
        }
    }

    /// Something else that somebody drops here must not move anything.
    private static func effect(in dropped: String) -> Int? {
        let start = "bonebox effect "
        return dropped.hasPrefix(start) ? Int(dropped.dropFirst(start.count)) : nil
    }
}

/// The name on the front of the amp. Click it to take another amp.
private struct AmpLogo: View {
    let model: AppModel
    let track: Status.Track

    var body: some View {
        VStack(spacing: 0) {
            if track.amp == .boneshaker1 {
                CrossedBones().frame(width: 54, height: 30).allowsHitTesting(false)
            }
            if track.amps.count > 1 {
                Menu {
                    ForEach(track.amps, id: \.self) { amp in
                        Button(amp.name) { model.send(.setAmp(track: track.id, amp)) }
                    }
                } label: {
                    Text("\(name) \(Image(systemName: "chevron.down"))")
                        .frame(minHeight: Look.Height.small.rawValue)
                        .contentShape(.rect)
                }
                .menuStyle(.button)
                .menuIndicator(.hidden)
                .buttonStyle(.plain)
                .help("Choose another amp")
            } else {
                Text(name).allowsHitTesting(false)
            }
        }
        .font(.look(track.amp == .boneshaker1 ? .heading : .title))
        .foregroundStyle(Look.bone)
        .fixedSize()
    }

    private var name: String { track.amp.name }
}

private struct AddEffectButton: View {
    @Bindable var model: AppModel

    var body: some View {
        Button("+ Add effect") { model.asksForEffect = true }
            .buttonStyle(BigButton())
            .popover(isPresented: $model.asksForEffect, arrowEdge: .top) {
                AddEffectPopover(model: model)
            }
    }
}

struct AddEffectPopover: View {
    let model: AppModel

    /// A track has only one amp.
    private var kinds: [EffectKind] {
        let hasAmp = model.track?.effects.contains { $0.kind == .amp } ?? false
        return EffectKind.allCases.filter { $0 != .amp || !hasAmp }
    }

    var body: some View {
        PopoverFrame("Add effect") {
            Grid(horizontalSpacing: 10, verticalSpacing: 10) {
                ForEach(Array(stride(from: 0, to: kinds.count, by: 2)), id: \.self) { first in
                    GridRow {
                        ForEach(kinds[first..<min(first + 2, kinds.count)], id: \.self) { kind in
                            button(kind)
                        }
                    }
                }
            }
        }
    }

    private func button(_ kind: EffectKind) -> some View {
        Button {
            model.add(effect: kind)
        } label: {
            VStack(alignment: .leading, spacing: 4) {
                HStack(alignment: .firstTextBaseline) {
                    Text(model.track.map(kind.name) ?? "").font(.look(.title))
                    Spacer()
                    Text(model.track.map(kind.term) ?? "")
                }
                Text(kind.hint).font(.look(.small)).foregroundStyle(Look.soft)
            }
            .padding(.horizontal, 14)
            .frame(width: 290, height: Look.Height.huge.rawValue)
            .background(Look.raised, in: .rect(cornerRadius: Look.Radius.large))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }
}

extension Status.Effect {
    func name(on track: Status.Track) -> String { kind.name(on: track) }
}

extension EffectKind {
    /// What we call it.
    func name(on track: Status.Track) -> String {
        switch self {
        case .gate: "Rest in Peace"
        case .compressor: "Backbone"
        case .overdrive: "Funny Bone"
        case .distortion: "Skullcrusher"
        case .amp: track.amp.name
        case .chorus: "Wishbone"
        case .delay: "Phantom Limb"
        case .reverb: "Catacomb"
        }
    }

    /// What everybody else calls it.
    func term(on track: Status.Track) -> String {
        switch self {
        case .gate: "Noise gate"
        case .amp: track.amp == .clean1 || track.amp == .drums1 ? "Clean" : "Amp"
        default: rawValue.capitalized
        }
    }

    /// The amp has no picture, because it isn't a pedal.
    var art: GearArt? {
        switch self {
        case .gate: .tombstone
        case .compressor: .spine
        case .overdrive: .elbow
        case .distortion: .skull
        case .amp: nil
        case .chorus: .wishbone
        case .delay: .echoes
        case .reverb: .crypt
        }
    }

    var hint: String {
        switch self {
        case .gate: "Silences the hum when you don't play"
        case .compressor: "Evens out loud and quiet notes"
        case .overdrive: "Warm, and follows how hard you play"
        case .distortion: "Hard and heavy at any volume"
        case .amp: "The amp of this track"
        case .chorus: "Makes one guitar sound like two"
        case .delay: "Echoes"
        case .reverb: "The sound of a room"
        }
    }
}

extension Amp {
    var name: String {
        switch self {
        case .guitar1: "Guitar amp (old)"
        case .guitar2: "Guitar amp"
        case .bass1: "Bass amp (old)"
        case .bass2: "Bass amp"
        case .boneshaker1: "Boneshaker"
        case .clean1, .drums1: "Preamp"
        }
    }
}
