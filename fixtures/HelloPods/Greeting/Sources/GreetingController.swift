import UIKit

/// Shows one resource of each kind: a xib, a picture of a catalogue and a text.
public final class GreetingController: UIViewController {
    private static let bundle = Bundle(for: GreetingController.self)

    public init() {
        super.init(nibName: "Card", bundle: Self.bundle)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("not in a storyboard")
    }

    public override func viewDidLoad() {
        super.viewDidLoad()
        let file = Self.bundle.url(forResource: "words", withExtension: "txt")!
        let label = UILabel(frame: CGRect(x: 20, y: 120, width: 280, height: 40))
        label.text = try! String(contentsOf: file, encoding: .utf8)
        view.addSubview(label)
        let picture = UIImage(named: "Picture", in: Self.bundle, compatibleWith: nil)!
        let pictureView = UIImageView(image: picture)
        pictureView.frame = CGRect(x: 20, y: 180, width: 100, height: 100)
        view.addSubview(pictureView)
    }
}
