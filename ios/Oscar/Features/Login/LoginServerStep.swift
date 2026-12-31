import SwiftUI

/// The first step of the login: the address of the instance, as people know it from the browser.
struct ServerStep: View {
    @Binding var server: String
    let submit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Instanz").font(.title2.weight(.bold))
            Text("Gib die Adresse ein, unter der du Oscar im Browser öffnest.")
                .font(.subheadline)
                .foregroundStyle(.secondary)
        }
        HStack(spacing: 10) {
            Image(systemName: "globe")
                .foregroundStyle(.secondary)
            // `verbatim`: through LocalizedStringKey the URL is auto-linked and drawn in the accent colour.
            TextField(text: $server, prompt: Text(verbatim: "oscar.feuerwehr.example")) {
                Text("Adresse")
            }
            .textContentType(.URL)
            .keyboardType(.URL)
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .submitLabel(.continue)
            .onSubmit(submit)
        }
        .padding(.horizontal, 14)
        .frame(height: 50)
        .background(Color.brandSurfaceMuted, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }
}
