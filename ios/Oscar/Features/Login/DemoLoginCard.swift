import SwiftUI

/// Shown after "Server prüfen" when the server is a public demo instance: the published admin
/// login and a one-tap sign-in with it.
struct DemoLoginCard: View {
    let demo: DemoInfo
    let isSending: Bool
    let signIn: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Label("Demo-Zugang", systemImage: "sparkles")
                .font(.headline)
            Text("Dieser Server ist eine öffentliche Demo. Melde dich ohne E-Mail mit dem Demo-Admin an.")
                .font(.subheadline)
                .foregroundStyle(.secondary)
            VStack(alignment: .leading, spacing: 8) {
                credential("E-Mail", value: demo.loginEmail)
                credential("Code", value: demo.loginCode, monospaced: true)
            }
            Text("Alle Daten werden täglich um \(demo.resetsAt) Uhr zurückgesetzt.")
                .font(.footnote)
                .foregroundStyle(.secondary)
            Button(action: signIn) {
                if isSending {
                    ProgressView().tint(.white)
                } else {
                    Text("Als Demo-Admin anmelden")
                }
            }
            .buttonStyle(BrandButtonStyle())
            .disabled(isSending)
        }
        .padding(20)
        .frame(maxWidth: .infinity, alignment: .leading)
        .card()
    }

    private func credential(_ label: String, value: String, monospaced: Bool = false) -> some View {
        HStack(spacing: 8) {
            Text(label)
                .font(.footnote)
                .foregroundStyle(.secondary)
                .frame(width: 56, alignment: .leading)
            // `verbatim`: through LocalizedStringKey the address is auto-linked and drawn in the accent colour.
            Text(verbatim: value)
                .font(monospaced ? .body.weight(.semibold).monospacedDigit() : .body.weight(.medium))
                .textSelection(.enabled)
        }
    }
}
