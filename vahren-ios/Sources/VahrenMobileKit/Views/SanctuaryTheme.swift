import SwiftUI

/// Adaptive design tokens matching Vahren's warm linen + obsidian + brushed gold palette
/// across both Light and Dark system appearances.
public enum SanctuaryTheme {
    public static let vaultGold = Color(red: 0.784, green: 0.569, blue: 0.165)
    public static let familySage = Color(red: 0.082, green: 0.502, blue: 0.239)

    #if canImport(UIKit)
    public static let paperBackground = Color(uiColor: .systemGroupedBackground)
    public static let cardBackground = Color(uiColor: .secondarySystemGroupedBackground)
    public static let inkPrimary = Color(uiColor: .label)
    public static let inkSecondary = Color(uiColor: .secondaryLabel)
    #else
    public static let paperBackground = Color(red: 0.965, green: 0.949, blue: 0.922)
    public static let cardBackground = Color.white
    public static let inkPrimary = Color.primary
    public static let inkSecondary = Color.secondary
    #endif
}
