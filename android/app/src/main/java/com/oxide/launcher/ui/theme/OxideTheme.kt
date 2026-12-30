package com.oxide.launcher.ui.theme

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.SelectableChipColors
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// Exact Oxide Desktop Slate Dark + Oxidized Copper + Patina palette
val ZincBg = Color(0xFF16191D)
val OxideSidebarBg = Color(0xFF121519)
val ZincCard = Color(0xFF1D2127)
val ZincCardAlt = Color(0xFF252A32)
val OxideHover = Color(0xFF2E343E)
val ZincBorder = Color(0xFF303742)
val OxideBorderHover = Color(0xFF46505F)
val ZincFg = Color(0xFFE6EBF1)
val OxideBodyFg = Color(0xFFC6CEDA)
val ZincMuted = Color(0xFF94A0B0)
val OxideGreen = Color(0xFFD47744) // Oxidized Copper (Primary button / active highlight)
val OxidePrimaryFg = Color(0xFF14110F)
val OxideBlue = Color(0xFF4EC8B8) // Verdigris Patina (Secondary accent)
val OxideRed = Color(0xFFF87171) // Destructive
val OxideSuccess = Color(0xFF34D399) // Status badge only
val OxideAmber = Color(0xFFD47744)

val OxideButtonShape = RoundedCornerShape(10.dp)
val OxideCardShape = RoundedCornerShape(12.dp)

@Composable
fun OxideTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            background = ZincBg,
            surface = ZincCard,
            surfaceVariant = ZincCardAlt,
            surfaceContainerLowest = OxideSidebarBg,
            surfaceContainerLow = ZincBg,
            surfaceContainer = ZincCard,
            surfaceContainerHigh = ZincCard,
            surfaceContainerHighest = ZincCardAlt,
            primary = OxideGreen,
            onPrimary = OxidePrimaryFg,
            primaryContainer = OxideGreen.copy(alpha = 0.18f),
            onPrimaryContainer = OxideGreen,
            secondary = OxideBlue,
            onSecondary = OxidePrimaryFg,
            secondaryContainer = ZincCardAlt,
            onSecondaryContainer = OxideGreen,
            onBackground = ZincFg,
            onSurface = ZincFg,
            onSurfaceVariant = ZincMuted,
            outline = ZincBorder,
            outlineVariant = ZincBorder,
        ),
        content = content,
    )
}

@Composable
fun oxideFilterChipColors(): SelectableChipColors = FilterChipDefaults.filterChipColors(
    containerColor = ZincCard,
    labelColor = ZincMuted,
    selectedContainerColor = OxideGreen.copy(alpha = 0.16f),
    selectedLabelColor = OxideGreen,
    selectedLeadingIconColor = OxideGreen,
)

@Composable
fun oxideNavBarItemColors() = NavigationBarItemDefaults.colors(
    selectedIconColor = OxideGreen,
    selectedTextColor = OxideGreen,
    indicatorColor = OxideGreen.copy(alpha = 0.16f),
    unselectedIconColor = ZincMuted,
    unselectedTextColor = ZincMuted,
)

@Composable
fun OxideCard(
    modifier: Modifier = Modifier,
    borderColor: Color = ZincBorder,
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(
        color = ZincCard,
        shape = OxideCardShape,
        border = BorderStroke(1.dp, borderColor),
        modifier = modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            content = content,
        )
    }
}

@Composable
fun BadgeChip(text: String, @Suppress("UNUSED_PARAMETER") color: Color = ZincMuted) {
    Surface(
        color = ZincCardAlt,
        shape = RoundedCornerShape(4.dp),
        border = BorderStroke(1.dp, ZincBorder),
    ) {
        Text(
            text = text,
            color = ZincMuted,
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium,
            modifier = Modifier.padding(horizontal = 7.dp, vertical = 2.dp),
        )
    }
}

@Composable
fun StatusBadge(text: String, dotColor: Color) {
    Surface(
        color = ZincCardAlt,
        shape = RoundedCornerShape(4.dp),
        border = BorderStroke(1.dp, ZincBorder),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
            modifier = Modifier.padding(horizontal = 7.dp, vertical = 2.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(dotColor),
            )
            Text(
                text = text,
                color = ZincFg,
                fontSize = 11.sp,
                fontWeight = FontWeight.Medium,
            )
        }
    }
}
