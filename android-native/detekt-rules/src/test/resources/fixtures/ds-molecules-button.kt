package com.gatuno.designsystem.components.molecules

import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

@Composable
fun AppButton(modifier: Modifier = Modifier) {
    Button(onClick = {}, modifier = modifier) { Text("Go") }
}
