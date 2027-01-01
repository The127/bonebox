import BoneboxWindow
import SwiftUI

@main
struct BoneboxApp: App {
    // Not @State, because its macro only comes with Xcode and we build without it.
    private let model = AppModel(library: .musicDirectory.appending(path: "Bonebox"))

    private let licenses = LicenseList()

    var body: some Scene {
        Window("Bonebox", id: "song") {
            SongWindow(model: model)
                .onAppear { model.showTheme() }
                .task { await model.runUntilCancelled() }
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1360, height: 850)
        .commands { SongCommands(model: model) }

        Window("Licenses", id: LicensesButton.window) { LicensesView(list: licenses) }
            .defaultSize(width: 860, height: 600)
            .defaultLaunchBehavior(.suppressed)
            .restorationBehavior(.disabled)
    }
}
