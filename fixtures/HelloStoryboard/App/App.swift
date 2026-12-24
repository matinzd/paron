import UIKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?
}

final class ViewController: UIViewController {
    @IBOutlet private var label: UILabel!

    override func viewDidLoad() {
        super.viewDidLoad()
        label.text = "Outlet set, image \(UIImage(named: "Sample") == nil ? "missing" : "found")"
    }
}
