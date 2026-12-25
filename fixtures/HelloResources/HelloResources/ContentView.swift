import SwiftUI
import UIKit

/// Each image, colour and text has the name that is made from its catalogue.
struct ContentView: View {
    var body: some View {
        VStack(spacing: 16) {
            Image(.photo)
            Image(uiImage: .Icons.redSquare)
            Text(.welcome)
                .font(.largeTitle)
                .foregroundStyle(Color(.brand))
            Text(.greeting(name: "Paron"))
                .foregroundStyle(.brand)
            Text(.files(count: 1))
            Text(.files(count: 3))
            Text(.Errors.noNetwork)
        }
    }
}
