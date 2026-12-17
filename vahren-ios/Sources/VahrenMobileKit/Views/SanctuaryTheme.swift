import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

/// Refined Editorial Paper & Obsidian Dark design tokens shared across iOS Light and Dark modes.
public enum SanctuaryTheme {
    #if canImport(UIKit)
    public static let vaultGold = Color(uiColor: UIColor { traits in
        traits.userInterfaceStyle == .dark
            ? UIColor(red: 0.878, green: 0.702, blue: 0.353, alpha: 1.0) // #E0B35A Warm Gold (Dark)
            : UIColor(red: 0.651, green: 0.424, blue: 0.067, alpha: 1.0) // #A66C11 Brushed Gold (Light)
    })

    public static let familySage = Color(uiColor: UIColor { traits in
        traits.userInterfaceStyle == .dark
            ? UIColor(red: 0.204, green: 0.827, blue: 0.600, alpha: 1.0) // #34D399 Sage Emerald (Dark)
            : UIColor(red: 0.082, green: 0.502, blue: 0.239, alpha: 1.0) // #15803D Deep Sage (Light)
    })

    public static let paperBackground = Color(uiColor: UIColor { traits in
        traits.userInterfaceStyle == .dark
            ? UIColor(red: 0.055, green: 0.059, blue: 0.067, alpha: 1.0) // #0E0F11 Obsidian
            : UIColor(red: 0.980, green: 0.973, blue: 0.961, alpha: 1.0) // #FAF8F5 Warm Alabaster
    })

    public static let cardBackground = Color(uiColor: UIColor { traits in
        traits.userInterfaceStyle == .dark
            ? UIColor(red: 0.086, green: 0.094, blue: 0.110, alpha: 1.0) // #16181C Elevated Obsidian
            : UIColor.white
    })

    public static let subtleFill = Color(uiColor: UIColor { traits in
        traits.userInterfaceStyle == .dark
            ? UIColor(red: 0.118, green: 0.129, blue: 0.149, alpha: 1.0)
            : UIColor(red: 0.945, green: 0.929, blue: 0.902, alpha: 1.0) // #F1EDE6 Warm Stone
    })

    public static let borderSubtle = Color(uiColor: UIColor { traits in
        traits.userInterfaceStyle == .dark
            ? UIColor(white: 1.0, alpha: 0.09)
            : UIColor(red: 0.110, green: 0.098, blue: 0.090, alpha: 0.09)
    })

    public static let inkPrimary = Color(uiColor: UIColor { traits in
        traits.userInterfaceStyle == .dark
            ? UIColor(red: 0.961, green: 0.953, blue: 0.933, alpha: 1.0) // #F5F3EE
            : UIColor(red: 0.110, green: 0.098, blue: 0.090, alpha: 1.0) // #1C1917
    })

    public static let inkSecondary = Color(uiColor: UIColor { traits in
        traits.userInterfaceStyle == .dark
            ? UIColor(red: 0.706, green: 0.690, blue: 0.659, alpha: 1.0) // #B4B0A8
            : UIColor(red: 0.341, green: 0.325, blue: 0.306, alpha: 1.0) // #57534E
    })
    #else
    public static let vaultGold = Color(red: 0.651, green: 0.424, blue: 0.067)
    public static let familySage = Color(red: 0.082, green: 0.502, blue: 0.239)
    public static let paperBackground = Color(red: 0.980, green: 0.973, blue: 0.961)
    public static let cardBackground = Color.white
    public static let subtleFill = Color(red: 0.945, green: 0.929, blue: 0.902)
    public static let borderSubtle = Color.black.opacity(0.09)
    public static let inkPrimary = Color.primary
    public static let inkSecondary = Color.secondary
    #endif
}
