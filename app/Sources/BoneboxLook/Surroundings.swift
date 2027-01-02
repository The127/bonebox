import SwiftUI

/// A line at the top of the window that says something important, with what you can do
/// about it. A problem is always visible, and never in a dialog that stops you.
package struct Notice<Action: View>: View {
    package enum Kind {
        case problem, good

        fileprivate var symbol: String {
            self == .problem ? "exclamationmark.triangle.fill" : "checkmark.circle.fill"
        }

        fileprivate var color: Color { self == .problem ? Look.warning : Look.good }
    }

    private let text: String
    private let kind: Kind
    private let action: Action

    package init(_ text: String, kind: Kind = .problem, @ViewBuilder action: () -> Action) {
        (self.text, self.kind, self.action) = (text, kind, action())
    }

    package var body: some View {
        HStack(spacing: 14) {
            Image(systemName: kind.symbol).foregroundStyle(kind.color)
            Text(text).fixedSize(horizontal: false, vertical: true)
            Spacer()
            action
        }
        .modifier(NoticeBar())
    }
}

/// A short message about something that happened while you work. It floats over the window, so
/// that nothing moves below your pointer, and clicks go through it. It can't have a button.
package struct Toast: View {
    private let text: String
    private let key: String
    private let action: String

    /// The key and what it does are for going back or going on, like "⌘Z" and "takes it back".
    package init(_ text: String, key: String, action: String) {
        (self.text, self.key, self.action) = (text, key, action)
    }

    package var body: some View {
        HStack(spacing: 10) {
            Image(systemName: "checkmark.circle.fill").foregroundStyle(Look.good)
            Text(text).lineLimit(2)
            HStack(spacing: 6) {
                KeyHint(key)
                Text(action)
            }
            .foregroundStyle(Look.soft)
            .fixedSize()
        }
        .font(.look(.body))
        .foregroundStyle(Look.ink)
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .background(Look.raised, in: .rect(cornerRadius: Look.Radius.large))
        .overlay {
            RoundedRectangle(cornerRadius: Look.Radius.large).strokeBorder(Look.line)
        }
        .shadow(radius: 8)
        .allowsHitTesting(false)
    }
}

/// The bar behind a notice.
package struct NoticeBar: ViewModifier {
    package init() {}

    package func body(content: Content) -> some View {
        content
            .font(.look(.body))
            .padding(.horizontal, 20)
            .padding(.vertical, 10)
            .background(Look.raised)
    }
}

/// What every popover has in common.
package struct PopoverFrame<Content: View>: View {
    private let title: String?
    private let width: CGFloat?
    private let content: Content

    package init(_ title: String? = nil, width: CGFloat? = nil, @ViewBuilder content: () -> Content)
    {
        (self.title, self.width, self.content) = (title, width, content())
    }

    package var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            if let title { Text(title).font(.look(.title)) }
            content
        }
        .font(.look(.body))
        .foregroundStyle(Look.ink)
        .padding(22)
        .frame(width: width)
        .background(Look.panel)
    }
}

/// Shows the key that does the same as a button.
package struct KeyHint: View {
    private let key: String

    package init(_ key: String) { self.key = key }

    package var body: some View {
        Text(key)
            .font(.look(.caption, isStrong: true)).fontDesign(.rounded)
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
            .overlay {
                RoundedRectangle(cornerRadius: Look.Radius.small)
                    .strokeBorder(lineWidth: 1).opacity(0.4)
            }
            .accessibilityHidden(true)
    }
}

/// Puts views next to each other and starts a new line when one is full.
package struct Flow: Layout {
    private let spacing: Double

    package init(spacing: Double) { self.spacing = spacing }

    package func sizeThatFits(
        proposal: ProposedViewSize, subviews: Subviews, cache: inout ()
    ) -> CGSize {
        let places = places(of: subviews, width: proposal.width ?? .infinity)
        return CGSize(
            width: places.map(\.maxX).max() ?? 0, height: places.map(\.maxY).max() ?? 0)
    }

    package func placeSubviews(
        in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()
    ) {
        for (view, place) in zip(subviews, places(of: subviews, width: bounds.width)) {
            view.place(
                at: CGPoint(x: bounds.minX + place.minX, y: bounds.minY + place.minY),
                proposal: ProposedViewSize(place.size))
        }
    }

    private func places(of views: Subviews, width: Double) -> [CGRect] {
        var next = CGPoint.zero
        var lineHeight = 0.0
        return views.map { view in
            let size = view.sizeThatFits(.unspecified)
            if next.x > 0, next.x + size.width > width {
                next = CGPoint(x: 0, y: next.y + lineHeight + spacing)
                lineHeight = 0
            }
            defer { next.x += size.width + spacing }
            lineHeight = max(lineHeight, size.height)
            return CGRect(origin: next, size: size)
        }
    }
}
