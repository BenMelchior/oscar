import SwiftUI

/// Leading slide-in navigation opened from the logo — the web's mobile `Sheet` in
/// `AppLayout.tsx`. Lists every native page (bar or not) and Einstellungen; a tap outside, a
/// leftward swipe or the VoiceOver escape gesture closes it.
struct AppMenu: View {
    @Environment(AppRouter.self) private var router
    @GestureState private var dragOffset: CGFloat = 0

    var body: some View {
        GeometryReader { geometry in
            let width = min(geometry.size.width * 0.8, 360)
            ZStack(alignment: .leading) {
                if router.menuPresented {
                    Color.black.opacity(0.35)
                        .ignoresSafeArea()
                        .onTapGesture { close() }
                        .accessibilityLabel("Menü schließen")
                        .accessibilityAddTraits(.isButton)
                        .transition(.opacity)
                    panel
                        .frame(width: width)
                        .offset(x: min(0, dragOffset))
                        .gesture(swipeToClose(width: width))
                        .transition(.move(edge: .leading))
                }
            }
            .animation(.snappy(duration: 0.25), value: router.menuPresented)
        }
        .allowsHitTesting(router.menuPresented)
    }

    private var panel: some View {
        VStack(alignment: .leading, spacing: 4) {
            OscarWordmark()
                .padding(.horizontal, 12)
                .padding(.top, 12)
                .padding(.bottom, 16)
            ForEach(AppTab.allCases) { tab in
                item(tab.title, systemImage: tab.systemImage, selected: router.currentPage == tab) {
                    router.open(tab)
                }
            }
            Divider()
                .overlay(Color.brandBorder)
                .padding(.vertical, 8)
            item("Einstellungen", systemImage: "gearshape", selected: false) {
                close()
                router.settingsPresented = true
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 12)
        .frame(maxHeight: .infinity, alignment: .top)
        .background(Color.brandSurface.ignoresSafeArea())
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape) { close() }
    }

    private func item(
        _ title: String,
        systemImage: String,
        selected: Bool,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Image(systemName: systemImage)
                    .frame(width: 24)
                Text(title)
                Spacer(minLength: 0)
            }
            .font(.body.weight(selected ? .semibold : .regular))
            .foregroundStyle(selected ? Color.accentColor : Color.primary)
            .padding(.horizontal, 12)
            .padding(.vertical, 12)
            .background(
                selected ? Color.brandPrimarySoft : Color.clear,
                in: RoundedRectangle(cornerRadius: 10, style: .continuous)
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private func swipeToClose(width: CGFloat) -> some Gesture {
        DragGesture(minimumDistance: 12)
            .updating($dragOffset) { value, state, _ in
                state = value.translation.width
            }
            .onEnded { value in
                if value.predictedEndTranslation.width < -width / 3 {
                    close()
                }
            }
    }

    private func close() {
        router.menuPresented = false
    }
}
