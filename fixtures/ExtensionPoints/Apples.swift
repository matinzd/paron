import ExtensionFoundation
import Photos

// The Info.plist of the project has the name of this extension point.
@main
struct Upload: PHBackgroundResourceUploadExtension {
    func process() -> PHBackgroundResourceUploadProcessingResult { .completed }
    func notifyTermination() {}
}
