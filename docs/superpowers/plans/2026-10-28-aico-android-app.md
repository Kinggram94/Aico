# Aico 安卓客户端实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 从零构建 Kotlin + Jetpack Compose 的 Aico 安卓客户端：扫码连接桌面 Aico，浏览并运行 ComfyUI 工作流，查看进度与结果，并使用 Aico 聊天。

**Architecture:** 单模块 Compose 应用；`AppGraph` 手动依赖注入；`AicoClient` 用 OkHttp 直连 Aico 远程服务（Bearer session）；工作流、聊天、事件轮询分仓库；无本地数据库，桌面端是唯一事实源。

**Tech Stack:** Kotlin 2.0 / Jetpack Compose / Material 3 / OkHttp / kotlinx.serialization / Coil 3 / CameraX + ZXing / Media3 / DataStore / Keystore。

**Spec:** `D:\Auteur\Auteur-tauri\docs\superpowers\specs\2026-10-28-aico-android-comfy-design.md`

**前置依赖:** 桌面端计划 `2026-10-28-aico-remote-comfy-api.md` 已执行完成（否则工作流与上传接口不存在）。

## Global Constraints

- 工程目录 `D:\Auteur\Aico-Android`，包名 `com.aico.mobile`，应用名 `Aico`，versionName `0.1.0`，versionCode `1`。
- minSdk 26，compileSdk/targetSdk 35，Kotlin 2.0.21，AGP 8.9.1，Gradle 8.11.1，JDK 21（编译目标 17）。
- 所有界面中文；深色固定；使用 Aico 颜色 token：背景 `#121213`、卡片 `#1C1C1E`、浮层 `#222224`、描边 `#2C2C2F`、主文字 `#F5F5F7`、次要 `#98989E`、危险 `#EB6A6A`、成功 `#6EBE96`、警告 `#D6A64E`、主色 `#0091FF`。
- 手机端不保存生成状态；不做前台服务、通知、图库、工作流编辑、视频素材上传。
- 局域网允许明文 HTTP，但所有请求必须带 Bearer session；session 用 Keystore AES-GCM 加密存储。
- 不把 session、配对码、请求体写日志。
- 工具链装在 `D:\Android`；签名 keystore 放 `D:\Android\keys`，不进仓库。
- 未获用户明确同意前不执行 `git commit`；每个任务的提交步骤先征求确认。
- 验收方式：Android 35 模拟器手动连接 `10.0.2.2:4318`；扫码解析由单元测试覆盖。

---

### Task 1: 安装工具链并创建可编译的空工程

**Files:**
- Create: `D:\Auteur\Aico-Android\settings.gradle.kts`
- Create: `D:\Auteur\Aico-Android\build.gradle.kts`
- Create: `D:\Auteur\Aico-Android\gradle.properties`
- Create: `D:\Auteur\Aico-Android\.gitignore`
- Create: `D:\Auteur\Aico-Android\local.properties`
- Create: `D:\Auteur\Aico-Android\app\build.gradle.kts`
- Create: `D:\Auteur\Aico-Android\app\proguard-rules.pro`
- Create: `D:\Auteur\Aico-Android\app\src\main\AndroidManifest.xml`
- Create: `D:\Auteur\Aico-Android\app\src\main\res\values\strings.xml`
- Create: `D:\Auteur\Aico-Android\app\src\main\res\values\themes.xml`
- Create: `D:\Auteur\Aico-Android\app\src\main\res\xml\network_security_config.xml`
- Create: `D:\Auteur\Aico-Android\app\src\main\res\xml\file_paths.xml`
- Create: `D:\Auteur\Aico-Android\app\src\main\java\com\aico\mobile\MainActivity.kt`
- Create: `D:\Auteur\Aico-Android\app\src\main\java\com\aico\mobile\AicoApplication.kt`
- Create: `D:\Auteur\Aico-Android\app\src\main\java\com\aico\mobile\ui\theme\Theme.kt`
- Create: `D:\Auteur\Aico-Android\app\src\test\java\com\aico\mobile\SmokeTest.kt`

**Interfaces:**
- Produces: 可运行 `assembleDebug` 的标准 Compose 工程；后续所有任务在此工程内添加文件。
- Produces: `AicoTheme(content)` 深色主题。

- [ ] **Step 1: 安装 JDK 21**

```bash
mkdir -p /d/Android
cd /d/Android
curl -L --fail -o jdk21.zip "https://api.adoptium.net/v3/binary/latest/21/ga/windows/x64/jdk/hotspot/normal/eclipse"
tar -xf jdk21.zip
mv jdk-21* jdk21
export JAVA_HOME="D:\\Android\\jdk21"
export PATH="$JAVA_HOME/bin:$PATH"
java -version
```

Expected: `openjdk version "21..."`。

- [ ] **Step 2: 安装 Android SDK 与构建工具**

```bash
cd /d/Android
curl -L --fail -o cmdline-tools.zip "https://dl.google.com/android/repository/commandlinetools-win-16111833_latest.zip"
mkdir -p /d/Android/sdk/cmdline-tools
tar -xf cmdline-tools.zip -C /d/Android/sdk/cmdline-tools
mv /d/Android/sdk/cmdline-tools/cmdline-tools /d/Android/sdk/cmdline-tools/latest
export ANDROID_HOME="D:\\Android\\sdk"
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
yes | "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager.bat" --licenses > /dev/null 2>&1 || true
"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager.bat" "platform-tools" "platforms;android-35" "build-tools;35.0.0" "emulator" "system-images;android-35;google_apis;x86_64" "extras;google;Android_Emulator_Hypervisor_Driver"
```

Expected: 全部 `done`。若某个包失败，重跑同一条 `sdkmanager` 命令。

- [ ] **Step 3: 安装模拟器加速驱动并创建 AVD**

```bash
cd /d/Android/sdk/extras/google/Android_Emulator_Hypervisor_Driver
cmd //c silent_install.bat
/d/Android/sdk/emulator/emulator.exe -accel-check
/d/Android/sdk/cmdline-tools/latest/bin/avdmanager.bat create avd -n AicoPhone -k "system-images;android-35;google_apis;x86_64" -d pixel_7 --force
```

Expected: `-accel-check` 输出 `AEHD ... is installed and ready`。若失败，记录错误并改用真机（`adb devices`），不要用 `-accel off` 长时间跑 UI。

- [ ] **Step 4: 安装 Gradle 8.11.1**

```bash
cd /d/Android
curl -L --fail -o gradle.zip "https://services.gradle.org/distributions/gradle-8.11.1-bin.zip"
tar -xf gradle.zip
ls /d/Android/gradle-8.11.1/bin/gradle
```

- [ ] **Step 5: 创建 Gradle 工程文件**

`settings.gradle.kts`：

```kotlin
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "Aico"
include(":app")
```

`build.gradle.kts`：

```kotlin
plugins {
    id("com.android.application") version "8.9.1" apply false
    id("org.jetbrains.kotlin.android") version "2.0.21" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.0.21" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "2.0.21" apply false
}
```

`gradle.properties`：

```properties
org.gradle.jvmargs=-Xmx3g -Dfile.encoding=UTF-8
android.useAndroidX=true
kotlin.code.style=official
android.nonTransitiveRClass=true
```

`.gitignore`：

```gitignore
.gradle/
build/
app/build/
local.properties
keystore.properties
*.jks
.idea/
.DS_Store
.acceptance/
```

`local.properties`：

```properties
sdk.dir=D:/Android/sdk
```

- [ ] **Step 6: 创建 app 模块构建文件**

`app/build.gradle.kts`：

```kotlin
import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

val keystoreProps = Properties().apply {
    val file = rootProject.file("keystore.properties")
    if (file.exists()) file.inputStream().use { load(it) }
}

android {
    namespace = "com.aico.mobile"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.aico.mobile"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
        vectorDrawables { useSupportLibrary = true }
    }

    signingConfigs {
        create("release") {
            if (keystoreProps.isNotEmpty()) {
                storeFile = file(keystoreProps.getProperty("storeFile"))
                storePassword = keystoreProps.getProperty("storePassword")
                keyAlias = keystoreProps.getProperty("keyAlias")
                keyPassword = keystoreProps.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = if (keystoreProps.isNotEmpty()) {
                signingConfigs.getByName("release")
            } else {
                signingConfigs.getByName("debug")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    packaging {
        resources.excludes += "/META-INF/{AL2.0,LGPL2.1}"
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.navigation:navigation-compose:2.8.5")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.datastore:datastore-preferences:1.1.1")
    implementation("androidx.core:core-ktx:1.15.0")

    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")

    implementation("io.coil-kt.coil3:coil-compose:3.0.4")
    implementation("io.coil-kt.coil3:coil-network-okhttp:3.0.4")

    implementation("androidx.camera:camera-core:1.4.1")
    implementation("androidx.camera:camera-camera2:1.4.1")
    implementation("androidx.camera:camera-lifecycle:1.4.1")
    implementation("androidx.camera:camera-view:1.4.1")
    implementation("com.google.zxing:core:3.5.3")

    implementation("androidx.media3:media3-exoplayer:1.5.1")
    implementation("androidx.media3:media3-ui:1.5.1")

    debugImplementation("androidx.compose.ui:ui-tooling")

    testImplementation("junit:junit:4.13.2")
    testImplementation("com.squareup.okhttp3:mockwebserver:4.12.0")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.9.0")
}
```

`app/proguard-rules.pro`：

```proguard
# 无额外规则
```

- [ ] **Step 7: 创建清单、资源与最小 Activity**

`app/src/main/AndroidManifest.xml`：

```xml
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">

    <uses-permission android:name="android.permission.INTERNET" />
    <uses-permission android:name="android.permission.CAMERA" />
    <uses-permission
        android:name="android.permission.WRITE_EXTERNAL_STORAGE"
        android:maxSdkVersion="28" />
    <uses-feature android:name="android.hardware.camera.any" android:required="false" />

    <application
        android:name=".AicoApplication"
        android:allowBackup="false"
        android:icon="@mipmap/ic_launcher"
        android:label="@string/app_name"
        android:networkSecurityConfig="@xml/network_security_config"
        android:supportsRtl="false"
        android:theme="@style/Theme.Aico">
        <activity
            android:name=".MainActivity"
            android:exported="true"
            android:screenOrientation="portrait"
            android:windowSoftInputMode="adjustResize">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
        <provider
            android:name="androidx.core.content.FileProvider"
            android:authorities="${applicationId}.fileprovider"
            android:exported="false"
            android:grantUriPermissions="true">
            <meta-data
                android:name="android.support.FILE_PROVIDER_PATHS"
                android:resource="@xml/file_paths" />
        </provider>
    </application>
</manifest>
```

`res/values/strings.xml`：

```xml
<resources>
    <string name="app_name">Aico</string>
</resources>
```

`res/values/themes.xml`：

```xml
<resources>
    <style name="Theme.Aico" parent="android:style/Theme.Material.NoActionBar">
        <item name="android:fontFamily">sans</item>
        <item name="android:windowBackground">#121213</item>
        <item name="android:statusBarColor">#121213</item>
        <item name="android:navigationBarColor">#121213</item>
        <item name="android:windowLightStatusBar">false</item>
    </style>
</resources>
```

`res/xml/network_security_config.xml`：

```xml
<?xml version="1.0" encoding="utf-8"?>
<network-security-config>
    <base-config cleartextTrafficPermitted="true" />
</network-security-config>
```

`res/xml/file_paths.xml`：

```xml
<?xml version="1.0" encoding="utf-8"?>
<paths>
    <cache-path name="shared" path="shared/" />
</paths>
```

`MainActivity.kt`：

```kotlin
package com.aico.mobile

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.material3.Text
import com.aico.mobile.ui.theme.AicoTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            AicoTheme {
                Text("Aico")
            }
        }
    }
}
```

`AicoApplication.kt`：

```kotlin
package com.aico.mobile

import android.app.Application

class AicoApplication : Application()
```

`ui/theme/Theme.kt`：

```kotlin
package com.aico.mobile.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

val AicoBlack = Color(0xFF121213)
val AicoCard = Color(0xFF1C1C1E)
val AicoElevated = Color(0xFF222224)
val AicoBorder = Color(0xFF2C2C2F)
val AicoText = Color(0xFFF5F5F7)
val AicoMuted = Color(0xFF98989E)
val AicoPrimary = Color(0xFF0091FF)
val AicoDanger = Color(0xFFEB6A6A)
val AicoSuccess = Color(0xFF6EBE96)
val AicoWarning = Color(0xFFD6A64E)

private val AicoColors = darkColorScheme(
    primary = AicoPrimary,
    onPrimary = Color.White,
    background = AicoBlack,
    onBackground = AicoText,
    surface = AicoCard,
    onSurface = AicoText,
    surfaceVariant = AicoElevated,
    onSurfaceVariant = AicoMuted,
    outline = AicoBorder,
    error = AicoDanger,
)

private val AicoShapes = Shapes(
    extraSmall = RoundedCornerShape(8.dp),
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(12.dp),
    large = RoundedCornerShape(16.dp),
    extraLarge = RoundedCornerShape(20.dp),
)

@Composable
fun AicoTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = AicoColors, shapes = AicoShapes, content = content)
}
```

应用图标：复制 Aico 现有图标（不复制第三方素材）：

```bash
mkdir -p /d/Auteur/Aico-Android/app/src/main/res/mipmap-xxxhdpi
cp /d/Auteur/Auteur-tauri/src-tauri/icons/128x128@2x.png /d/Auteur/Aico-Android/app/src/main/res/mipmap-xxxhdpi/ic_launcher.png
```

`SmokeTest.kt`：

```kotlin
package com.aico.mobile

import org.junit.Assert.assertEquals
import org.junit.Test

class SmokeTest {
    @Test
    fun toolchain_runs() {
        assertEquals(2, 1 + 1)
    }
}
```

- [ ] **Step 8: 生成 Gradle wrapper**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
/d/Android/gradle-8.11.1/bin/gradle wrapper --gradle-version 8.11.1 --distribution-type bin
```

Expected: 生成 `gradlew`、`gradlew.bat`、`gradle/wrapper/gradle-wrapper.jar`。

- [ ] **Step 9: 构建与单测**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
./gradlew :app:testDebugUnitTest :app:assembleDebug --stacktrace
```

Expected: `BUILD SUCCESSFUL`，APK 位于 `app/build/outputs/apk/debug/app-debug.apk`。

- [ ] **Step 10: 启动模拟器并安装**

```bash
export ANDROID_HOME="D:\\Android\\sdk"
/d/Android/sdk/emulator/emulator.exe -avd AicoPhone -gpu host -no-snapshot -no-boot-anim &
/d/Android/sdk/platform-tools/adb.exe wait-for-device
cd /d/Auteur/Aico-Android
/d/Android/sdk/platform-tools/adb.exe install -r app/build/outputs/apk/debug/app-debug.apk
```

Expected: 模拟器桌面出现 Aico，打开显示深色背景和「Aico」文字。

- [ ] **Step 11: 提交（需用户确认）**

```bash
cd /d/Auteur/Aico-Android
git init
git add .
git commit -m "chore: scaffold Aico Android app"
```

---

### Task 2: DTO、二维码解析、分辨率计算与事件解析（纯逻辑 TDD）

**Files:**
- Create: `app/src/main/java/com/aico/mobile/data/dto/Dtos.kt`
- Create: `app/src/main/java/com/aico/mobile/data/api/ApiError.kt`
- Create: `app/src/main/java/com/aico/mobile/util/PairQrParser.kt`
- Create: `app/src/main/java/com/aico/mobile/util/Resolution.kt`
- Create: `app/src/main/java/com/aico/mobile/util/BaseUrls.kt`
- Create: `app/src/main/java/com/aico/mobile/data/api/RunEvent.kt`
- Test: `app/src/test/java/com/aico/mobile/PairQrParserTest.kt`
- Test: `app/src/test/java/com/aico/mobile/ResolutionTest.kt`
- Test: `app/src/test/java/com/aico/mobile/BaseUrlsTest.kt`
- Test: `app/src/test/java/com/aico/mobile/DtoTest.kt`
- Test: `app/src/test/java/com/aico/mobile/RunEventTest.kt`

**Interfaces:**
- Produces: `PairPayload(baseUrl, token, protocol, capabilities, name)` 与 `PairQrParser.parse(raw): PairPayload?`。
- Produces: `computeSize(ratio: AspectRatio, megapixels: Double, multiple: Int): Pair<Int, Int>`。
- Produces: `BaseUrls.normalize(raw): String`。
- Produces: 全部网络 DTO、`RunEvent` 密封接口与 `RunEventParser.parse(JsonObject): RunEvent?`。

- [ ] **Step 1: 写五个失败测试**

`PairQrParserTest.kt`：

```kotlin
package com.aico.mobile

import com.aico.mobile.util.PairQrParser
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PairQrParserTest {
    @Test
    fun parses_protocol_two_payload() {
        val payload = PairQrParser.parse(
            "http://192.168.1.5:4318/?token=ABCD2345&v=2&cap=chat,comfy&name=%E4%B9%A6%E6%88%BF"
        )!!
        assertEquals("http://192.168.1.5:4318", payload.baseUrl)
        assertEquals("ABCD2345", payload.token)
        assertEquals(2, payload.protocol)
        assertEquals(setOf("chat", "comfy"), payload.capabilities)
        assertEquals("书房", payload.name)
    }

    @Test
    fun treats_missing_version_as_legacy_chat_only() {
        val payload = PairQrParser.parse("http://10.0.0.8:4318/?token=ABCD2345")!!
        assertEquals(1, payload.protocol)
        assertEquals(emptySet<String>(), payload.capabilities)
        assertNull(payload.name)
    }

    @Test
    fun https_uses_default_port_when_omitted() {
        val payload = PairQrParser.parse("https://example.trycloudflare.com/?token=ABCD2345&v=2")!!
        assertEquals("https://example.trycloudflare.com:443", payload.baseUrl)
    }

    @Test
    fun rejects_non_http_and_missing_token() {
        assertNull(PairQrParser.parse("ftp://host/?token=ABCD2345"))
        assertNull(PairQrParser.parse("http://host:4318/?v=2"))
        assertNull(PairQrParser.parse("not a url"))
    }
}
```

`ResolutionTest.kt`：

```kotlin
package com.aico.mobile

import com.aico.mobile.util.AspectRatios
import com.aico.mobile.util.computeSize
import org.junit.Assert.assertEquals
import org.junit.Test

class ResolutionTest {
    private val ratio1x1 = AspectRatios.first { it.label == "1:1" }
    private val ratio16x9 = AspectRatios.first { it.label == "16:9" }

    @Test
    fun square_one_megapixel_is_1024() {
        assertEquals(1024 to 1024, computeSize(ratio1x1, 1.0, 64))
    }

    @Test
    fun widescreen_snaps_to_multiple() {
        assertEquals(1344 to 768, computeSize(ratio16x9, 1.0, 64))
    }

    @Test
    fun weird_multiple_is_clamped() {
        val (w, h) = computeSize(ratio1x1, 1.0, 0)
        assertEquals(1024, w)
        assertEquals(1024, h)
    }
}
```

`BaseUrlsTest.kt`：

```kotlin
package com.aico.mobile

import com.aico.mobile.util.BaseUrls
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class BaseUrlsTest {
    @Test
    fun adds_http_scheme_and_default_port() {
        assertEquals("http://192.168.1.5:4318", BaseUrls.normalize("192.168.1.5"))
    }

    @Test
    fun https_without_port_uses_443() {
        assertEquals("https://demo.trycloudflare.com:443", BaseUrls.normalize("https://demo.trycloudflare.com"))
    }

    @Test
    fun rejects_non_http() {
        assertNull(BaseUrls.normalize("ftp://host"))
        assertNull(BaseUrls.normalize(""))
    }
}
```

`DtoTest.kt`：

```kotlin
package com.aico.mobile

import com.aico.mobile.data.dto.RunRequest
import com.aico.mobile.data.dto.WorkflowListResponse
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DtoTest {
    private val json = Json { ignoreUnknownKeys = true; explicitNulls = false }

    @Test
    fun decodes_workflow_list_with_unknown_fields() {
        val raw = """
            {"comfy":{"state":"running","detail":""},
             "workflows":[{"filename":"a/b.json","name":"B","folder":"a","kind":"image",
             "models":["m"],"promptMode":"structured","hasNegative":true,
             "requiresMedia":false,"mediaTargets":[],"supportsResolution":true,
             "resolution":{"multiple":64,"currentWidth":1024,"currentHeight":1024,
             "currentRatio":"1:1","currentMegapixels":1.0},"outputs":["image"],
             "runnable":true,"runNote":null,"futureField":42}],
             "extra":true}
        """.trimIndent()
        val parsed = json.decodeFromString<WorkflowListResponse>(raw)
        assertEquals("running", parsed.comfy.state)
        assertEquals("structured", parsed.workflows[0].promptMode)
        assertTrue(parsed.workflows[0].supportsResolution)
        assertEquals(64, parsed.workflows[0].resolution!!.multiple)
    }

    @Test
    fun encodes_run_request_in_camel_case_without_nulls() {
        val encoded = json.encodeToString(
            RunRequest.serializer(),
            RunRequest(conversationId = "c1", filename = "a.json", prompt = "hi")
        )
        assertTrue(encoded.contains("\"conversationId\":\"c1\""))
        assertTrue(!encoded.contains("negativePrompt"))
    }
}
```

`RunEventTest.kt`：

```kotlin
package com.aico.mobile

import com.aico.mobile.data.api.RunEvent
import com.aico.mobile.data.api.RunEventParser
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class RunEventTest {
    private fun parse(raw: String) = RunEventParser.parse(Json.parseToJsonElement(raw).jsonObject)

    @Test
    fun parses_generation_event() {
        val event = parse("""{"type":"generation","phase":"queued","promptId":"p1","elapsedMs":0,"queuePosition":2}""")
        assertEquals(RunEvent.Generation("queued", "p1", 0L, 2), event)
    }

    @Test
    fun parses_artifact_and_done() {
        val artifact = parse("""{"type":"artifact","attachments":[{"id":"a1","name":"x.png","mime":"image/png","kind":"image","size":12}]}""")
        assertTrue(artifact is RunEvent.Artifact)
        assertEquals("a1", (artifact as RunEvent.Artifact).attachments[0].id)

        val done = parse("""{"type":"done","assistantMessage":{"id":"m1","conversationId":"c1","role":"assistant","content":"ok","metadata":{}},"conversation":{"id":"c1","title":"t"}}""")
        assertTrue(done is RunEvent.Done)
        assertEquals("ok", (done as RunEvent.Done).assistant.content)
    }

    @Test
    fun ignores_unknown_event() {
        assertEquals(null, parse("""{"type":"toolStarted","id":"1"}"""))
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
./gradlew :app:testDebugUnitTest --tests "com.aico.mobile.*" --stacktrace
```

Expected: 编译失败，类不存在。

- [ ] **Step 3: 实现 DTO**

`Dtos.kt`：

```kotlin
package com.aico.mobile.data.dto

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject

@Serializable data class PairRequest(val token: String)

@Serializable data class PairResponse(val session: String)

@Serializable
data class StatusResponse(
    val ok: Boolean = false,
    val protocol: Int = 1,
    val version: String = "",
    val capabilities: List<String> = emptyList(),
)

@Serializable data class ComfyState(val state: String = "stopped", val detail: String = "")

@Serializable
data class MediaTargetInfo(
    val nodeId: String = "",
    val inputName: String = "",
    val title: String = "",
    val kind: String = "image",
    val label: String = "",
)

@Serializable
data class ResolutionInfo(
    val multiple: Int = 64,
    val currentWidth: Int? = null,
    val currentHeight: Int? = null,
    val currentRatio: String? = null,
    val currentMegapixels: Double? = null,
)

@Serializable
data class WorkflowInfo(
    val filename: String,
    val name: String,
    val folder: String = "",
    val kind: String = "image",
    val models: List<String> = emptyList(),
    val promptMode: String = "simple",
    val hasNegative: Boolean = false,
    val requiresMedia: Boolean = false,
    val mediaTargets: List<MediaTargetInfo> = emptyList(),
    val supportsResolution: Boolean = false,
    val resolution: ResolutionInfo? = null,
    val outputs: List<String> = emptyList(),
    val runnable: Boolean = false,
    val runNote: String? = null,
)

@Serializable
data class WorkflowListResponse(
    val comfy: ComfyState = ComfyState(),
    val workflows: List<WorkflowInfo> = emptyList(),
)

@Serializable
data class MediaRef(
    val attachmentId: String? = null,
    val assetId: String? = null,
    val slot: String? = null,
)

@Serializable
data class RunRequest(
    val conversationId: String? = null,
    val filename: String,
    val prompt: String = "",
    val negativePrompt: String? = null,
    val aspectRatio: String? = null,
    val megapixels: Double? = null,
    val attachmentIds: List<String> = emptyList(),
    val media: List<MediaRef> = emptyList(),
)

@Serializable
data class RunResponse(
    @SerialName("runId") val runId: String,
    @SerialName("conversationId") val conversationId: String,
)

@Serializable
data class Attachment(
    val id: String,
    val name: String = "",
    val mime: String = "",
    val kind: String = "image",
    val size: Long = 0,
    val width: Int? = null,
    val height: Int? = null,
    val createdAt: Long = 0,
)

@Serializable
data class Conversation(
    val id: String,
    val title: String = "",
    val createdAt: Long = 0,
    val updatedAt: Long = 0,
    val messageCount: Long = 0,
    val lastMessage: String = "",
    val lastMessageAt: Long? = null,
)

@Serializable
data class Message(
    val id: String,
    val conversationId: String = "",
    val role: String = "",
    val content: String = "",
    val reasoning: String = "",
    val metadata: JsonObject = JsonObject(emptyMap()),
    val createdAt: Long = 0,
)

@Serializable
data class EventsResponse(
    val events: List<JsonObject> = emptyList(),
    val finished: Boolean = false,
    val next: Int = 0,
)

@Serializable
data class SendMessageRequest(
    val content: String,
    val attachmentIds: List<String> = emptyList(),
)

@Serializable
data class SendMessageResponse(
    @SerialName("runId") val runId: String,
    @SerialName("conversationId") val conversationId: String,
)

@Serializable data class ApprovalRequest(val approved: Boolean)
```

`ApiError.kt`：

```kotlin
package com.aico.mobile.data.api

import java.io.IOException

open class ApiException(val status: Int, message: String) : IOException(message)

class UnauthorizedException(message: String) : ApiException(401, message)
```

- [ ] **Step 4: 实现二维码解析**

`PairQrParser.kt`：

```kotlin
package com.aico.mobile.util

import java.net.URI
import java.net.URLDecoder

data class PairPayload(
    val baseUrl: String,
    val token: String,
    val protocol: Int,
    val capabilities: Set<String>,
    val name: String?,
)

object PairQrParser {
    fun parse(raw: String): PairPayload? {
        val uri = runCatching { URI(raw.trim()) }.getOrNull() ?: return null
        val scheme = uri.scheme?.lowercase() ?: return null
        if (scheme != "http" && scheme != "https") return null
        val host = uri.host ?: return null
        val query = parseQuery(uri.rawQuery)
        val token = query["token"]?.trim().orEmpty()
        if (token.isEmpty()) return null
        val port = when {
            uri.port > 0 -> uri.port
            scheme == "https" -> 443
            else -> 4318
        }
        val protocol = query["v"]?.toIntOrNull() ?: 1
        val capabilities = query["cap"]
            ?.split(',')
            ?.map { it.trim() }
            ?.filter { it.isNotEmpty() }
            ?.toSet()
            ?: emptySet()
        val name = query["name"]?.trim()?.takeIf { it.isNotEmpty() }
        return PairPayload(
            baseUrl = "$scheme://$host:$port",
            token = token,
            protocol = protocol,
            capabilities = capabilities,
            name = name,
        )
    }

    private fun parseQuery(raw: String?): Map<String, String> {
        if (raw.isNullOrBlank()) return emptyMap()
        return runCatching {
            raw.split('&').mapNotNull { part ->
                val index = part.indexOf('=')
                if (index <= 0) return@mapNotNull null
                val key = URLDecoder.decode(part.substring(0, index), "UTF-8")
                val value = URLDecoder.decode(part.substring(index + 1), "UTF-8")
                key to value
            }.toMap()
        }.getOrDefault(emptyMap())
    }
}
```

- [ ] **Step 5: 实现 URL 归一化与分辨率**

`BaseUrls.kt`：

```kotlin
package com.aico.mobile.util

import java.net.URI

object BaseUrls {
    fun normalize(raw: String): String? {
        val trimmed = raw.trim().trimEnd('/')
        if (trimmed.isEmpty()) return null
        val withScheme = if ("://" in trimmed) trimmed else "http://$trimmed"
        val uri = runCatching { URI(withScheme) }.getOrNull() ?: return null
        val scheme = uri.scheme?.lowercase() ?: return null
        if (scheme != "http" && scheme != "https") return null
        val host = uri.host ?: return null
        val port = when {
            uri.port > 0 -> uri.port
            scheme == "https" -> 443
            else -> 4318
        }
        return "$scheme://$host:$port"
    }
}
```

`Resolution.kt`：

```kotlin
package com.aico.mobile.util

import kotlin.math.roundToInt
import kotlin.math.sqrt

data class AspectRatio(val label: String, val w: Int, val h: Int)

val AspectRatios = listOf(
    AspectRatio("1:1", 1, 1),
    AspectRatio("4:3", 4, 3),
    AspectRatio("3:2", 3, 2),
    AspectRatio("16:9", 16, 9),
    AspectRatio("9:16", 9, 16),
    AspectRatio("2:3", 2, 3),
    AspectRatio("3:4", 3, 4),
)

val MegapixelOptions = listOf(0.5, 1.0, 2.0)

fun computeSize(ratio: AspectRatio, megapixels: Double, multiple: Int): Pair<Int, Int> {
    val snap = multiple.coerceIn(1, 128)
    val pixels = megapixels * 1024.0 * 1024.0
    val scale = sqrt(pixels / (ratio.w.toDouble() * ratio.h.toDouble()))
    val width = maxOf(snap, (ratio.w * scale / snap).roundToInt() * snap)
    val height = maxOf(snap, (ratio.h * scale / snap).roundToInt() * snap)
    return width to height
}
```

- [ ] **Step 6: 实现事件解析**

`RunEvent.kt`：

```kotlin
package com.aico.mobile.data.api

import com.aico.mobile.data.dto.Attachment
import com.aico.mobile.data.dto.Conversation
import com.aico.mobile.data.dto.Message
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull

sealed interface RunEvent {
    data class Status(val message: String) : RunEvent
    data class Generation(
        val phase: String,
        val promptId: String?,
        val elapsedMs: Long?,
        val queuePosition: Int?,
    ) : RunEvent
    data class Artifact(val attachments: List<Attachment>) : RunEvent
    data class Delta(val content: String) : RunEvent
    data class ApprovalRequested(val id: String, val tool: String, val detail: String) : RunEvent
    data class ApprovalResolved(val id: String, val approved: Boolean) : RunEvent
    data class Done(val assistant: Message, val conversation: Conversation) : RunEvent
    data class Error(val message: String, val assistant: Message?) : RunEvent
    data class Cancelled(val assistant: Message?) : RunEvent
    data object Finished : RunEvent
}

object RunEventParser {
    private val json = Json { ignoreUnknownKeys = true; explicitNulls = false }

    fun parse(element: JsonObject): RunEvent? {
        return when (element["type"]?.jsonPrimitive?.contentOrNull) {
            "status" -> RunEvent.Status(element["message"]?.jsonPrimitive?.contentOrNull.orEmpty())
            "delta" -> RunEvent.Delta(element["content"]?.jsonPrimitive?.contentOrNull.orEmpty())
            "generation" -> RunEvent.Generation(
                phase = element["phase"]?.jsonPrimitive?.contentOrNull.orEmpty(),
                promptId = element["promptId"]?.jsonPrimitive?.contentOrNull,
                elapsedMs = element["elapsedMs"]?.jsonPrimitive?.longOrNull,
                queuePosition = element["queuePosition"]?.jsonPrimitive?.intOrNull,
            )
            "artifact" -> element["attachments"]?.let {
                RunEvent.Artifact(json.decodeFromJsonElement<List<Attachment>>(it))
            }
            "approvalRequested" -> RunEvent.ApprovalRequested(
                id = element["id"]?.jsonPrimitive?.contentOrNull.orEmpty(),
                tool = element["tool"]?.jsonPrimitive?.contentOrNull.orEmpty(),
                detail = element["detail"]?.jsonPrimitive?.contentOrNull.orEmpty(),
            )
            "approvalResolved" -> RunEvent.ApprovalResolved(
                id = element["id"]?.jsonPrimitive?.contentOrNull.orEmpty(),
                approved = element["approved"]?.jsonPrimitive?.booleanOrNull ?: false,
            )
            "done" -> {
                val assistant = element["assistantMessage"] ?: return null
                val conversation = element["conversation"] ?: return null
                RunEvent.Done(
                    json.decodeFromJsonElement(Message.serializer(), assistant),
                    json.decodeFromJsonElement(Conversation.serializer(), conversation),
                )
            }
            "error" -> RunEvent.Error(
                message = element["message"]?.jsonPrimitive?.contentOrNull.orEmpty(),
                assistant = element["assistantMessage"]?.let {
                    json.decodeFromJsonElement(Message.serializer(), it)
                },
            )
            "cancelled" -> RunEvent.Cancelled(
                element["assistantMessage"]?.let {
                    json.decodeFromJsonElement(Message.serializer(), it)
                }
            )
            else -> null
        }
    }
}
```

- [ ] **Step 7: 运行测试确认通过**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
./gradlew :app:testDebugUnitTest --tests "com.aico.mobile.*" --stacktrace
```

Expected: 全部 PASS。

- [ ] **Step 8: 提交（需用户确认）**

```bash
git add app/src/main/java/com/aico/mobile/data app/src/main/java/com/aico/mobile/util app/src/test
git commit -m "feat(android): add DTOs, pairing parser, resolution and run events"
```

### Task 3: 网络客户端、连接存储与应用图

**Files:**
- Create: `app/src/main/java/com/aico/mobile/data/api/AicoClient.kt`
- Create: `app/src/main/java/com/aico/mobile/data/api/UploadBody.kt`
- Create: `app/src/main/java/com/aico/mobile/data/store/SavedConnection.kt`
- Create: `app/src/main/java/com/aico/mobile/data/store/ConnectionStore.kt`
- Create: `app/src/main/java/com/aico/mobile/data/store/SecureSession.kt`
- Create: `app/src/main/java/com/aico/mobile/AppGraph.kt`
- Modify: `app/src/main/java/com/aico/mobile/AicoApplication.kt`
- Test: `app/src/test/java/com/aico/mobile/AicoClientTest.kt`
- Test: `app/src/test/java/com/aico/mobile/ConnectionCodecTest.kt`

**Interfaces:**
- Consumes: Task 2 的 DTO、`BaseUrls`、`ApiException`。
- Produces: `AicoClient`（全部接口方法）、`AicoClient.pair(baseUrl, token, http)`。
- Produces: `SavedConnection(id, name, baseUrl, mode, lastUsedAt, protocol, capabilities)`、`ConnectionCodec`。
- Produces: `AppGraph.pair/select/remove/restore`、`AppGraph.active: StateFlow<ActiveSession?>`、`AppGraph.expired`、`AppGraph.selectedWorkflow`。
- Produces: `ActiveSession(connection, client, protocol, capabilities)`，`supportsComfy` 派生属性。

- [ ] **Step 1: 写失败测试**

`AicoClientTest.kt`：

```kotlin
package com.aico.mobile

import com.aico.mobile.data.api.AicoClient
import com.aico.mobile.data.api.UnauthorizedException
import com.aico.mobile.data.dto.Attachment
import com.aico.mobile.data.dto.RunRequest
import kotlinx.coroutines.test.runTest
import okhttp3.OkHttpClient
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class AicoClientTest {
    private lateinit var server: MockWebServer

    @Before
    fun setUp() {
        server = MockWebServer().apply { start() }
    }

    @After
    fun tearDown() {
        server.shutdown()
    }

    private fun client(): AicoClient {
        val base = server.url("/").toString().trimEnd('/')
        return AicoClient(base, "sess-1", OkHttpClient())
    }

    @Test
    fun sends_bearer_and_parses_workflows() = runTest {
        server.enqueue(
            MockResponse().setBody(
                """{"comfy":{"state":"running","detail":""},"workflows":[{"filename":"a.json","name":"A","runnable":true}]}"""
            )
        )
        val response = client().workflows()
        val request = server.takeRequest()
        assertEquals("Bearer sess-1", request.getHeader("Authorization"))
        assertEquals("/api/comfy/workflows", request.path)
        assertEquals("running", response.comfy.state)
        assertEquals("A", response.workflows.single().name)
    }

    @Test
    fun maps_401_to_unauthorized() = runTest {
        server.enqueue(MockResponse().setResponseCode(401).setBody("""{"error":"请先配对"}"""))
        val error = runCatching { client().status() }.exceptionOrNull()
        assertTrue(error is UnauthorizedException)
        assertEquals("请先配对", error!!.message)
    }

    @Test
    fun posts_run_request_as_camel_case() = runTest {
        server.enqueue(MockResponse().setBody("""{"runId":"r1","conversationId":"c1"}"""))
        val response = client().run(
            RunRequest(conversationId = "c1", filename = "a.json", prompt = "hi")
        )
        val body = server.takeRequest().body.readUtf8()
        assertTrue(body.contains("\"conversationId\":\"c1\""))
        assertEquals("r1", response.runId)
    }

    @Test
    fun uploads_image_with_encoded_filename() = runTest {
        server.enqueue(MockResponse().setBody("""{"id":"a1","name":"my image.png","mime":"image/png","kind":"image","size":3}"""))
        val attachment: Attachment = client().uploadImage(
            conversationId = "c1",
            bytes = byteArrayOf(1, 2, 3),
            mime = "image/png",
            name = "my image.png",
        )
        val request = server.takeRequest()
        assertEquals("my%20image.png", request.getHeader("X-Filename"))
        assertEquals("image/png", request.getHeader("Content-Type"))
        assertEquals("a1", attachment.id)
    }
}
```

`ConnectionCodecTest.kt`：

```kotlin
package com.aico.mobile

import com.aico.mobile.data.store.ConnectionCodec
import com.aico.mobile.data.store.SavedConnection
import org.junit.Assert.assertEquals
import org.junit.Test

class ConnectionCodecTest {
    @Test
    fun upsert_replaces_same_base_url_and_limits_to_five() {
        var list = emptyList<SavedConnection>()
        for (index in 1..6) {
            list = ConnectionCodec.upsert(
                list,
                SavedConnection(
                    id = "http://host:$index",
                    name = "PC $index",
                    baseUrl = "http://host:$index",
                    mode = "lan",
                    lastUsedAt = index.toLong(),
                ),
            )
        }
        assertEquals(5, list.size)
        assertEquals("PC 6", list.first().name)
        assertEquals("PC 2", list.last().name)

        val replaced = ConnectionCodec.upsert(
            list,
            SavedConnection("http://host:6", "改名", "http://host:6", "lan", 99),
        )
        assertEquals(5, replaced.size)
        assertEquals("改名", replaced.first().name)
    }

    @Test
    fun decode_ignores_corruption() {
        assertEquals(emptyList<SavedConnection>(), ConnectionCodec.decode("not json"))
        assertEquals(emptyList<SavedConnection>(), ConnectionCodec.decode(null))
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
./gradlew :app:testDebugUnitTest --tests "com.aico.mobile.AicoClientTest" --tests "com.aico.mobile.ConnectionCodecTest" --stacktrace
```

Expected: 编译失败，类不存在。

- [ ] **Step 3: 实现上传进度 Body 与客户端**

`UploadBody.kt`：

```kotlin
package com.aico.mobile.data.api

import okhttp3.MediaType
import okhttp3.RequestBody
import okio.BufferedSink

class ProgressRequestBody(
    private val bytes: ByteArray,
    private val mediaType: MediaType,
    private val onProgress: (sent: Long, total: Long) -> Unit,
) : RequestBody() {
    override fun contentType(): MediaType = mediaType
    override fun contentLength(): Long = bytes.size.toLong()

    override fun writeTo(sink: BufferedSink) {
        val chunk = 64 * 1024
        var offset = 0
        while (offset < bytes.size) {
            val count = minOf(chunk, bytes.size - offset)
            sink.write(bytes, offset, count)
            offset += count
            onProgress(offset.toLong(), bytes.size.toLong())
        }
    }
}
```

`AicoClient.kt`：

```kotlin
package com.aico.mobile.data.api

import com.aico.mobile.data.dto.ApprovalRequest
import com.aico.mobile.data.dto.Attachment
import com.aico.mobile.data.dto.Conversation
import com.aico.mobile.data.dto.EventsResponse
import com.aico.mobile.data.dto.Message
import com.aico.mobile.data.dto.PairRequest
import com.aico.mobile.data.dto.PairResponse
import com.aico.mobile.data.dto.RunRequest
import com.aico.mobile.data.dto.RunResponse
import com.aico.mobile.data.dto.SendMessageRequest
import com.aico.mobile.data.dto.SendMessageResponse
import com.aico.mobile.data.dto.StatusResponse
import com.aico.mobile.data.dto.WorkflowListResponse
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException
import java.net.URLEncoder

class AicoClient(
    val baseUrl: String,
    val session: String,
    private val http: OkHttpClient,
    private val json: Json = Json { ignoreUnknownKeys = true; explicitNulls = false },
) {
    private val jsonMedia = "application/json; charset=utf-8".toMediaType()

    suspend fun status(): StatusResponse = get("/api/status")

    suspend fun workflows(): WorkflowListResponse = get("/api/comfy/workflows")

    suspend fun conversations(): List<Conversation> = get("/api/conversations")

    suspend fun createConversation(): Conversation =
        post("/api/conversations", "{}")

    suspend fun messages(conversationId: String): List<Message> =
        get("/api/conversations/$conversationId/messages")

    suspend fun run(request: RunRequest): RunResponse =
        post("/api/comfy/runs", json.encodeToString(RunRequest.serializer(), request))

    suspend fun sendMessage(
        conversationId: String,
        content: String,
        attachmentIds: List<String>,
    ): SendMessageResponse = post(
        "/api/conversations/$conversationId/messages",
        json.encodeToString(
            SendMessageRequest.serializer(),
            SendMessageRequest(content = content, attachmentIds = attachmentIds),
        ),
    )

    suspend fun events(runId: String, since: Int): EventsResponse =
        get("/api/runs/$runId/events?since=$since")

    suspend fun cancel(runId: String) {
        postUnit("/api/runs/$runId/cancel")
    }

    suspend fun approve(id: String, approved: Boolean) {
        postUnit(
            "/api/approvals/$id",
            json.encodeToString(ApprovalRequest.serializer(), ApprovalRequest(approved)),
        )
    }

    suspend fun uploadImage(
        conversationId: String,
        bytes: ByteArray,
        mime: String,
        name: String,
        onProgress: (Long, Long) -> Unit = { _, _ -> },
    ): Attachment {
        val encodedName = URLEncoder.encode(name, "UTF-8").replace("+", "%20")
        val request = Request.Builder()
            .url("$baseUrl/api/conversations/$conversationId/attachments")
            .header("Authorization", "Bearer $session")
            .header("X-Filename", encodedName)
            .post(ProgressRequestBody(bytes, mime.toMediaType(), onProgress))
            .build()
        return execute(request)
    }

    suspend fun downloadAttachment(id: String): ByteArray = withContext(Dispatchers.IO) {
        val request = Request.Builder()
            .url("$baseUrl/api/attachments/$id")
            .header("Authorization", "Bearer $session")
            .get()
            .build()
        http.newCall(request).execute().use { response ->
            val bytes = response.body?.bytes() ?: ByteArray(0)
            if (!response.isSuccessful) {
                throw apiError(response.code, bytes.toString(Charsets.UTF_8), json)
            }
            bytes
        }
    }

    fun attachmentUrl(id: String): String = "$baseUrl/api/attachments/$id"

    private suspend inline fun <reified T> get(path: String): T =
        execute(
            Request.Builder()
                .url(baseUrl + path)
                .header("Authorization", "Bearer $session")
                .get()
                .build()
        )

    private suspend inline fun <reified T> post(path: String, body: String): T =
        execute(
            Request.Builder()
                .url(baseUrl + path)
                .header("Authorization", "Bearer $session")
                .post(body.toRequestBody(jsonMedia))
                .build()
        )

    private suspend fun postUnit(path: String, body: String = "{}") {
        withContext(Dispatchers.IO) {
            val request = Request.Builder()
                .url(baseUrl + path)
                .header("Authorization", "Bearer $session")
                .post(body.toRequestBody(jsonMedia))
                .build()
            http.newCall(request).execute().use { response ->
                if (!response.isSuccessful) {
                    throw apiError(response.code, response.body?.string().orEmpty(), json)
                }
            }
        }
    }

    private suspend inline fun <reified T> execute(request: Request): T =
        withContext(Dispatchers.IO) {
            http.newCall(request).execute().use { response ->
                val text = response.body?.string().orEmpty()
                if (!response.isSuccessful) throw apiError(response.code, text, json)
                if (text.isBlank()) throw ApiException(response.code, "服务器返回为空")
                json.decodeFromString<T>(text)
            }
        }

    companion object {
        suspend fun pair(
            baseUrl: String,
            token: String,
            http: OkHttpClient,
            json: Json = Json { ignoreUnknownKeys = true; explicitNulls = false },
        ): PairResponse = withContext(Dispatchers.IO) {
            val body = json.encodeToString(PairRequest.serializer(), PairRequest(token))
                .toRequestBody("application/json; charset=utf-8".toMediaType())
            val request = Request.Builder()
                .url("$baseUrl/api/pair")
                .post(body)
                .build()
            http.newCall(request).execute().use { response ->
                val text = response.body?.string().orEmpty()
                if (!response.isSuccessful) throw apiError(response.code, text, json)
                json.decodeFromString<PairResponse>(text)
            }
        }
    }
}

internal fun apiError(code: Int, text: String, json: Json): IOException {
    val message = runCatching {
        json.parseToJsonElement(text).jsonObject["error"]?.jsonPrimitive?.content
    }.getOrNull() ?: if (text.isBlank()) "请求失败（$code）" else text.take(200)
    return if (code == 401) UnauthorizedException(message) else ApiException(code, message)
}
```

- [ ] **Step 4: 实现连接存储与加密 session**

`SavedConnection.kt`：

```kotlin
package com.aico.mobile.data.store

import kotlinx.serialization.Serializable
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

@Serializable
data class SavedConnection(
    val id: String,
    val name: String,
    val baseUrl: String,
    val mode: String,
    val lastUsedAt: Long,
    val protocol: Int = 1,
    val capabilities: List<String> = emptyList(),
)

object ConnectionCodec {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    fun encode(items: List<SavedConnection>): String = json.encodeToString(items)

    fun decode(raw: String?): List<SavedConnection> =
        raw?.let {
            runCatching { json.decodeFromString<List<SavedConnection>>(it) }.getOrDefault(emptyList())
        } ?: emptyList()

    fun upsert(items: List<SavedConnection>, item: SavedConnection): List<SavedConnection> =
        (items.filterNot { it.id == item.id || it.baseUrl == item.baseUrl } + item)
            .sortedByDescending { it.lastUsedAt }
            .take(5)
}
```

`ConnectionStore.kt`：

```kotlin
package com.aico.mobile.data.store

import android.content.Context
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map

private val Context.connectionDataStore by preferencesDataStore(name = "aico_connections")

class ConnectionStore(private val context: Context) {
    private val key = stringPreferencesKey("connections")

    val connections: Flow<List<SavedConnection>> =
        context.connectionDataStore.data.map { ConnectionCodec.decode(it[key]) }

    suspend fun all(): List<SavedConnection> = connections.first()

    suspend fun save(item: SavedConnection) {
        context.connectionDataStore.edit { preferences ->
            preferences[key] = ConnectionCodec.encode(
                ConnectionCodec.upsert(ConnectionCodec.decode(preferences[key]), item)
            )
        }
    }

    suspend fun remove(id: String) {
        context.connectionDataStore.edit { preferences ->
            val items = ConnectionCodec.decode(preferences[key]).filterNot { it.id == id }
            preferences[key] = ConnectionCodec.encode(items)
        }
    }
}
```

`SecureSession.kt`：

```kotlin
package com.aico.mobile.data.store

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

class SecureSession(context: Context) {
    private val prefs = context.getSharedPreferences("aico_sessions", Context.MODE_PRIVATE)
    private val alias = "aico_session_key"

    fun save(connectionId: String, session: String) {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val payload = cipher.iv + cipher.doFinal(session.toByteArray(Charsets.UTF_8))
        prefs.edit()
            .putString(connectionId, Base64.encodeToString(payload, Base64.NO_WRAP))
            .apply()
    }

    fun load(connectionId: String): String? {
        val raw = prefs.getString(connectionId, null) ?: return null
        return runCatching {
            val payload = Base64.decode(raw, Base64.NO_WRAP)
            val iv = payload.copyOfRange(0, 12)
            val body = payload.copyOfRange(12, payload.size)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, iv))
            String(cipher.doFinal(body), Charsets.UTF_8)
        }.getOrElse {
            prefs.edit().remove(connectionId).apply()
            null
        }
    }

    fun remove(connectionId: String) {
        prefs.edit().remove(connectionId).apply()
    }

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getEntry(alias, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(
                alias,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build()
        )
        return generator.generateKey()
    }
}
```

- [ ] **Step 5: 实现 AppGraph**

`AppGraph.kt`：

```kotlin
package com.aico.mobile

import android.content.Context
import com.aico.mobile.data.api.AicoClient
import com.aico.mobile.data.api.UnauthorizedException
import com.aico.mobile.data.dto.WorkflowInfo
import com.aico.mobile.data.store.ConnectionStore
import com.aico.mobile.data.store.SavedConnection
import com.aico.mobile.data.store.SecureSession
import com.aico.mobile.util.BaseUrls
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import okhttp3.OkHttpClient
import java.net.URI
import java.util.concurrent.TimeUnit

data class ActiveSession(
    val connection: SavedConnection,
    val client: AicoClient,
    val protocol: Int,
    val capabilities: Set<String>,
) {
    val supportsComfy: Boolean get() = capabilities.contains("comfy")
}

class AppGraph(context: Context) {
    private val app = context.applicationContext
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val store = ConnectionStore(app)
    private val secure = SecureSession(app)
    private val http = OkHttpClient.Builder()
        .connectTimeout(5, TimeUnit.SECONDS)
        .readTimeout(120, TimeUnit.SECONDS)
        .followRedirects(false)
        .followSslRedirects(false)
        .build()

    private val _connections = MutableStateFlow<List<SavedConnection>>(emptyList())
    val connections: StateFlow<List<SavedConnection>> = _connections.asStateFlow()

    private val _active = MutableStateFlow<ActiveSession?>(null)
    val active: StateFlow<ActiveSession?> = _active.asStateFlow()

    private val _expired = MutableStateFlow(false)
    val expired: StateFlow<Boolean> = _expired.asStateFlow()

    val selectedWorkflow = MutableStateFlow<WorkflowInfo?>(null)

    init {
        scope.launch {
            store.connections.collect { _connections.value = it }
        }
    }

    suspend fun restore() {
        val list = _connections.value.ifEmpty { store.all() }
        val last = list.maxByOrNull { it.lastUsedAt } ?: return
        select(last.id)
    }

    suspend fun pair(
        baseUrlRaw: String,
        token: String,
        name: String?,
    ): Result<ActiveSession> = runCatching {
        val baseUrl = BaseUrls.normalize(baseUrlRaw) ?: error("地址格式不正确")
        val pair = AicoClient.pair(baseUrl, token, http)
        val client = AicoClient(baseUrl, pair.session, http)
        val status = client.status()
        val capabilities = if (status.protocol >= 2) status.capabilities else emptyList()
        val item = SavedConnection(
            id = baseUrl,
            name = name?.takeIf { it.isNotBlank() } ?: runCatching { URI(baseUrl).host }.getOrNull().orEmpty(),
            baseUrl = baseUrl,
            mode = if (baseUrl.startsWith("https://")) "public" else "lan",
            lastUsedAt = System.currentTimeMillis(),
            protocol = status.protocol,
            capabilities = capabilities,
        )
        secure.save(item.id, pair.session)
        store.save(item)
        ActiveSession(item, client, item.protocol, item.capabilities.toSet()).also {
            _active.value = it
            _expired.value = false
        }
    }

    suspend fun select(id: String): Result<ActiveSession> = runCatching {
        val item = store.all().firstOrNull { it.id == id } ?: error("连接不存在")
        val session = secure.load(id) ?: error("请重新扫码配对")
        val client = AicoClient(item.baseUrl, session, http)
        val active = try {
            val status = client.status()
            ActiveSession(
                item.copy(lastUsedAt = System.currentTimeMillis()),
                client,
                status.protocol,
                if (status.protocol >= 2) status.capabilities.toSet() else emptySet(),
            )
        } catch (error: UnauthorizedException) {
            _expired.value = true
            throw error
        } catch (_: Exception) {
            ActiveSession(item, client, item.protocol, item.capabilities.toSet())
        }
        store.save(active.connection)
        _active.value = active
        _expired.value = false
        active
    }

    suspend fun remove(id: String) {
        store.remove(id)
        secure.remove(id)
        if (_active.value?.connection?.id == id) _active.value = null
    }

    fun markExpired() {
        _expired.value = true
    }

    fun clearExpired() {
        _expired.value = false
    }
}
```

`AicoApplication.kt` 改为：

```kotlin
package com.aico.mobile

import android.app.Application

class AicoApplication : Application() {
    lateinit var graph: AppGraph
        private set

    override fun onCreate() {
        super.onCreate()
        graph = AppGraph(this)
    }
}
```

- [ ] **Step 6: 运行测试确认通过**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
./gradlew :app:testDebugUnitTest --tests "com.aico.mobile.AicoClientTest" --tests "com.aico.mobile.ConnectionCodecTest" --stacktrace
```

Expected: 全部 PASS。

- [ ] **Step 7: 编译**

```bash
./gradlew :app:assembleDebug --stacktrace
```

Expected: BUILD SUCCESSFUL。

- [ ] **Step 8: 提交（需用户确认）**

```bash
git add app/src/main/java/com/aico/mobile/data/api app/src/main/java/com/aico/mobile/data/store app/src/main/java/com/aico/mobile/AppGraph.kt app/src/main/java/com/aico/mobile/AicoApplication.kt app/src/test
git commit -m "feat(android): add API client, secure session and app graph"
```

### Task 4: 扫码配对、手动连接与连接列表

**Files:**
- Create: `app/src/main/java/com/aico/mobile/ui/scan/QrAnalyzer.kt`
- Create: `app/src/main/java/com/aico/mobile/ui/scan/ScanScreen.kt`
- Create: `app/src/main/java/com/aico/mobile/ui/pair/PairFlow.kt`
- Create: `app/src/main/java/com/aico/mobile/ui/components/Common.kt`
- Create: `app/src/main/java/com/aico/mobile/ui/AicoApp.kt`
- Modify: `app/src/main/java/com/aico/mobile/MainActivity.kt`
- Modify: `app/src/main/java/com/aico/mobile/AppGraph.kt`（加 `disconnect()`）

**Interfaces:**
- Consumes: `AppGraph.pair/select/remove`、`PairQrParser`、`BaseUrls`。
- Produces: `AicoApp(graph)` 根组合；`PairFlow(graph, onConnected)`；`ScanScreen(onResult, onClose)`；`QrAnalyzer(onResult)`；`LoadingOverlay`、`ErrorDialog`。
- Produces: 配对成功后 `graph.active` 非空，根界面进入主界面。

- [ ] **Step 1: 实现扫码分析器**

`ui/scan/QrAnalyzer.kt`：

```kotlin
package com.aico.mobile.ui.scan

import android.os.SystemClock
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer

class QrAnalyzer(private val onResult: (String) -> Unit) : ImageAnalysis.Analyzer {
    private val reader = MultiFormatReader().apply {
        setHints(
            mapOf(
                DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE),
                DecodeHintType.TRY_HARDER to true,
            )
        )
    }
    private var lastAt = 0L

    override fun analyze(image: ImageProxy) {
        val now = SystemClock.elapsedRealtime()
        if (now - lastAt < 200) {
            image.close()
            return
        }
        lastAt = now
        try {
            val plane = image.planes[0]
            val rowStride = plane.rowStride
            val data = ByteArray(image.width * image.height)
            var offset = 0
            for (row in 0 until image.height) {
                plane.buffer.position(row * rowStride)
                plane.buffer.get(data, offset, image.width)
                offset += image.width
            }
            val source = PlanarYUVLuminanceSource(
                data,
                image.width,
                image.height,
                0,
                0,
                image.width,
                image.height,
                false,
            )
            val bitmap = BinaryBitmap(HybridBinarizer(source))
            reader.decodeWithState(bitmap)?.text?.trim()?.takeIf { it.isNotEmpty() }?.let(onResult)
        } catch (_: Exception) {
            // 扫描帧失败不打断预览
        } finally {
            reader.reset()
            image.close()
        }
    }
}
```

- [ ] **Step 2: 实现扫码页面**

`ui/scan/ScanScreen.kt`：

```kotlin
package com.aico.mobile.ui.scan

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.FlashOn
import androidx.compose.material.icons.outlined.FlashOff
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import java.util.concurrent.Executors

@Composable
fun ScanScreen(onResult: (String) -> Unit, onClose: () -> Unit) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    var granted by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED
        )
    }
    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { granted = it }
    LaunchedEffect(Unit) {
        if (!granted) permissionLauncher.launch(Manifest.permission.CAMERA)
    }

    val previewView = remember {
        PreviewView(context).apply { scaleType = PreviewView.ScaleType.FILL_CENTER }
    }
    var camera by remember { mutableStateOf<Camera?>(null) }
    var torch by remember { mutableStateOf(false) }
    var reported by remember { mutableStateOf(false) }
    val analyzer = remember {
        QrAnalyzer { value ->
            if (!reported) {
                reported = true
                onResult(value)
            }
        }
    }
    val executor = remember { Executors.newSingleThreadExecutor() }

    DisposableEffect(granted, lifecycleOwner) {
        if (!granted) return@DisposableEffect onDispose { }
        val future = ProcessCameraProvider.getInstance(context)
        val listener = Runnable {
            val provider = future.get()
            val preview = Preview.Builder().build().also {
                it.setSurfaceProvider(previewView.surfaceProvider)
            }
            val analysis = ImageAnalysis.Builder()
                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                .build()
                .also { it.setAnalyzer(executor, analyzer) }
            provider.unbindAll()
            camera = provider.bindToLifecycle(
                lifecycleOwner,
                CameraSelector.DEFAULT_BACK_CAMERA,
                preview,
                analysis,
            )
        }
        future.addListener(listener, ContextCompat.getMainExecutor(context))
        onDispose {
            ProcessCameraProvider.getInstance(context).get().unbindAll()
            executor.shutdown()
        }
    }

    LaunchedEffect(torch) {
        camera?.cameraControl?.enableTorch(torch)
    }

    Box(Modifier.fillMaxSize().background(Color.Black)) {
        if (granted) {
            AndroidView({ previewView }, Modifier.fillMaxSize())
        }
        Row(
            Modifier.fillMaxWidth().padding(12.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onClose) {
                Icon(Icons.Outlined.Close, contentDescription = "关闭", tint = Color.White)
            }
            if (granted) {
                IconButton(onClick = { torch = !torch }) {
                    Icon(
                        if (torch) Icons.Outlined.FlashOn else Icons.Outlined.FlashOff,
                        contentDescription = "手电筒",
                        tint = Color.White,
                    )
                }
            }
        }
        Box(
            Modifier
                .align(Alignment.Center)
                .fillMaxWidth(0.7f)
                .border(2.dp, Color(0xFF0091FF), RoundedCornerShape(20.dp))
                .padding(top = 240.dp)
        )
        Column(
            Modifier.align(Alignment.BottomCenter).padding(24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            if (!granted) {
                Text("需要相机权限才能扫码", color = Color.White)
                Button(
                    onClick = { permissionLauncher.launch(Manifest.permission.CAMERA) },
                    modifier = Modifier.padding(top = 12.dp),
                ) { Text("授予权限") }
            } else {
                Text("对准电脑端 Aico 的二维码", color = Color.White)
                Text(
                    "设置 → 远程访问 → 开启 → 扫码",
                    color = Color(0xFF98989E),
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }
        }
    }
}
```

- [ ] **Step 3: 实现公共组件**

`ui/components/Common.kt`：

```kotlin
package com.aico.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.aico.mobile.ui.theme.AicoBlack
import com.aico.mobile.ui.theme.AicoCard
import com.aico.mobile.ui.theme.AicoMuted
import com.aico.mobile.ui.theme.AicoText

@Composable
fun LoadingOverlay(label: String) {
    Box(Modifier.fillMaxSize().background(AicoBlack.copy(alpha = 0.82f))) {
        Column(
            Modifier.align(Alignment.Center),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            CircularProgressIndicator(color = MaterialTheme.colorScheme.primary)
            Text(label, color = AicoText)
        }
    }
}

@Composable
fun ErrorDialog(message: String, onDismiss: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = AicoCard,
        title = { Text("连接失败", color = AicoText) },
        text = { Text(message, color = AicoMuted) },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("知道了") }
        },
    )
}

@Composable
fun StatusPill(text: String, color: Color, modifier: Modifier = Modifier) {
    Box(
        modifier
            .background(color.copy(alpha = 0.14f), RoundedCornerShape(999.dp))
            .padding(horizontal = 10.dp, vertical = 4.dp)
    ) {
        Text(text, color = color, style = MaterialTheme.typography.labelMedium)
    }
}
```

- [ ] **Step 4: 实现配对流程与连接列表**

`ui/pair/PairFlow.kt`：

```kotlin
package com.aico.mobile.ui.pair

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.aico.mobile.AppGraph
import com.aico.mobile.data.store.SavedConnection
import com.aico.mobile.ui.components.ErrorDialog
import com.aico.mobile.ui.components.LoadingOverlay
import com.aico.mobile.ui.components.StatusPill
import com.aico.mobile.ui.scan.ScanScreen
import com.aico.mobile.ui.theme.AicoBlack
import com.aico.mobile.ui.theme.AicoCard
import com.aico.mobile.ui.theme.AicoMuted
import com.aico.mobile.ui.theme.AicoText
import com.aico.mobile.util.PairQrParser
import kotlinx.coroutines.launch

private enum class PairMode { Connections, Scan, Manual }

@Composable
fun PairFlow(graph: AppGraph, onConnected: () -> Unit) {
    var mode by rememberSaveable { mutableStateOf(PairMode.Connections) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()

    fun pair(baseUrl: String, token: String, name: String?) {
        scope.launch {
            busy = true
            error = null
            graph.pair(baseUrl, token, name)
                .onSuccess { onConnected() }
                .onFailure { error = it.message ?: "配对失败" }
            busy = false
        }
    }

    when (mode) {
        PairMode.Scan -> ScanScreen(
            onResult = { raw ->
                val payload = PairQrParser.parse(raw)
                if (payload == null) {
                    error = "不是 Aico 配对二维码"
                } else {
                    mode = PairMode.Connections
                    pair(payload.baseUrl, payload.token, payload.name)
                }
            },
            onClose = { mode = PairMode.Connections },
        )
        PairMode.Manual -> ManualPairScreen(
            onBack = { mode = PairMode.Connections },
            onPair = { base, code -> pair(base, code, null) },
        )
        PairMode.Connections -> ConnectionsScreen(
            graph = graph,
            onScan = { mode = PairMode.Scan },
            onManual = { mode = PairMode.Manual },
            onError = { error = it },
        )
    }

    if (busy) LoadingOverlay("正在连接…")
    error?.let { ErrorDialog(message = it, onDismiss = { error = null }) }
}

@Composable
private fun ManualPairScreen(onBack: () -> Unit, onPair: (String, String) -> Unit) {
    var address by rememberSaveable { mutableStateOf("192.168.1.10:4318") }
    var code by rememberSaveable { mutableStateOf("") }
    Column(
        Modifier.fillMaxSize().background(AicoBlack).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text("手动连接", color = AicoText, style = MaterialTheme.typography.headlineSmall)
        Text("输入电脑端显示的地址和 8 位配对码", color = AicoMuted)
        OutlinedTextField(
            value = address,
            onValueChange = { address = it },
            label = { Text("地址") },
            placeholder = { Text("192.168.1.10:4318") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = code,
            onValueChange = { code = it.uppercase().take(8) },
            label = { Text("配对码") },
            singleLine = true,
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Characters),
            modifier = Modifier.fillMaxWidth(),
        )
        Button(
            onClick = { onPair(address, code) },
            enabled = address.isNotBlank() && code.length >= 4,
            modifier = Modifier.fillMaxWidth().height(50.dp),
        ) { Text("连接") }
        TextButton(onClick = onBack) { Text("返回") }
    }
}

@Composable
private fun ConnectionsScreen(
    graph: AppGraph,
    onScan: () -> Unit,
    onManual: () -> Unit,
    onError: (String) -> Unit,
) {
    val connections by graph.connections.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    Column(
        Modifier.fillMaxSize().background(AicoBlack).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text("连接 Aico", color = AicoText, style = MaterialTheme.typography.headlineMedium)
        Text("手机与电脑在同一网络即可；出门时可使用公网隧道二维码", color = AicoMuted)
        Button(onClick = onScan, modifier = Modifier.fillMaxWidth().height(52.dp)) {
            Icon(Icons.Outlined.QrCodeScanner, contentDescription = null)
            Spacer(Modifier.width(8.dp))
            Text("扫码连接")
        }
        TextButton(onClick = onManual) { Text("手动输入地址和配对码") }

        if (connections.isNotEmpty()) {
            Text("最近连接", color = AicoMuted, style = MaterialTheme.typography.labelLarge)
            LazyColumn(
                Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(connections, key = { it.id }) { item ->
                    ConnectionRow(
                        item = item,
                        onSelect = {
                            scope.launch {
                                graph.select(item.id).onFailure { onError(it.message ?: "连接失败") }
                            }
                        },
                        onDelete = { scope.launch { graph.remove(item.id) } },
                    )
                }
            }
        }
        if (connections.isEmpty()) {
            Spacer(Modifier.weight(1f))
        }
        Text(
            "电脑端：设置 → 远程访问 → 开启 → 用手机扫码",
            color = AicoMuted,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}

@Composable
private fun ConnectionRow(item: SavedConnection, onSelect: () -> Unit, onDelete: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .background(AicoCard, RoundedCornerShape(16.dp))
            .clickable(onClick = onSelect)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(item.name, color = AicoText, style = MaterialTheme.typography.titleSmall)
                Spacer(Modifier.width(8.dp))
                StatusPill(
                    text = if (item.mode == "public") "公网" else "局域网",
                    color = if (item.mode == "public") Color(0xFFD6A64E) else Color(0xFF6EBE96),
                )
            }
            Text(item.baseUrl, color = AicoMuted, style = MaterialTheme.typography.bodySmall)
        }
        IconButton(onClick = onDelete) {
            Icon(Icons.Outlined.Delete, contentDescription = "删除", tint = AicoMuted)
        }
    }
}
```

- [ ] **Step 5: 根组合与已连接主界面**

`ui/AicoApp.kt`：

```kotlin
package com.aico.mobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.aico.mobile.AppGraph
import com.aico.mobile.ui.pair.PairFlow
import com.aico.mobile.ui.theme.AicoBlack
import com.aico.mobile.ui.theme.AicoMuted
import com.aico.mobile.ui.theme.AicoSuccess
import com.aico.mobile.ui.theme.AicoText

@Composable
fun AicoApp(graph: AppGraph) {
    val active by graph.active.collectAsStateWithLifecycle()
    var ready by remember { mutableStateOf(false) }
    var switching by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        if (!ready) {
            graph.restore()
            ready = true
        }
    }
    LaunchedEffect(active?.connection?.id) {
        if (active != null) switching = false
    }

    when {
        !ready -> Box(Modifier.fillMaxSize().background(AicoBlack), contentAlignment = Alignment.Center) {
            CircularProgressIndicator(color = MaterialTheme.colorScheme.primary)
        }
        active == null || switching -> PairFlow(graph, onConnected = { switching = false })
        else -> ConnectedHome(graph, onSwitch = { switching = true })
    }
}

@Composable
private fun ConnectedHome(graph: AppGraph, onSwitch: () -> Unit) {
    val active by graph.active.collectAsStateWithLifecycle()
    val session = active ?: return
    Column(
        Modifier.fillMaxSize().background(AicoBlack).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        horizontalAlignment = Alignment.Start,
    ) {
        Text("已连接", color = AicoSuccess, style = MaterialTheme.typography.labelLarge)
        Text(session.connection.name, color = AicoText, style = MaterialTheme.typography.headlineMedium)
        Text(session.connection.baseUrl, color = AicoMuted)
        Text(
            if (session.supportsComfy) "ComfyUI 可用 · 协议 v${session.protocol}" else "仅聊天 · 协议 v${session.protocol}",
            color = AicoMuted,
        )
        Button(onClick = onSwitch, modifier = Modifier.padding(top = 8.dp)) {
            Text("切换连接")
        }
    }
}
```

`MainActivity.kt` 改为：

```kotlin
package com.aico.mobile

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import com.aico.mobile.ui.AicoApp
import com.aico.mobile.ui.theme.AicoTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val graph = (application as AicoApplication).graph
        setContent {
            AicoTheme {
                AicoApp(graph)
            }
        }
    }
}
```

- [ ] **Step 6: 给 AppGraph 加断开方法**

在 `AppGraph` 中加：

```kotlin
    fun disconnect() {
        _active.value = null
        _expired.value = false
    }
```

- [ ] **Step 7: 编译**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
./gradlew :app:assembleDebug --stacktrace
```

Expected: BUILD SUCCESSFUL。

- [ ] **Step 8: 模拟器验证配对**

1. 启动桌面 Aico，开启「设置 → 远程访问 → LAN」，记下配对码。
2. 启动模拟器，安装 APK。
3. App 打开 → 手动输入 `10.0.2.2:4318` + 配对码 → 连接。
4. 预期：进入「已连接」页，显示电脑名、地址、协议版本与「ComfyUI 可用」。
5. 输入错误配对码 → 显示「配对码无效或已过期」。

扫码路径：二维码解析已由 Task 2 单测覆盖；模拟器无法可靠展示电脑屏幕二维码，真机由用户自测。

- [ ] **Step 9: 提交（需用户确认）**

```bash
git add app/src/main/java/com/aico/mobile/ui app/src/main/java/com/aico/mobile/MainActivity.kt app/src/main/java/com/aico/mobile/AppGraph.kt
git commit -m "feat(android): add QR and manual pairing flow"
```

---

### Task 5: 主界面骨架、工作流列表与设置

**Files:**
- Create: `app/src/main/java/com/aico/mobile/ui/MainShell.kt`
- Create: `app/src/main/java/com/aico/mobile/ui/comfy/WorkflowListScreen.kt`
- Create: `app/src/main/java/com/aico/mobile/ui/settings/SettingsScreen.kt`
- Modify: `app/src/main/java/com/aico/mobile/ui/AicoApp.kt`（用 `MainShell` 替换 `ConnectedHome`）
- Test: 无新增单测；用模拟器 + 真实 Aico 验证。

**Interfaces:**
- Consumes: `ActiveSession.client.workflows()`、`graph.disconnect()`、`graph.markExpired()`。
- Produces: `MainShell(graph)`；`WorkflowListScreen(graph, onOpenSettings, onSelectWorkflow)`；`SettingsScreen(graph, onSwitchConnection)`。
- Produces: 工作流卡片点击写入 `graph.selectedWorkflow`，供 Task 6 运行页使用。

- [ ] **Step 1: 实现主界面骨架**

`ui/MainShell.kt`：

```kotlin
package com.aico.mobile.ui

import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.AutoAwesome
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.aico.mobile.AppGraph
import com.aico.mobile.ui.comfy.WorkflowListScreen
import com.aico.mobile.ui.settings.SettingsScreen

@Composable
fun MainShell(graph: AppGraph) {
    val nav = rememberNavController()
    val entry by nav.currentBackStackEntryAsState()
    val route = entry?.destination?.route

    Scaffold(
        bottomBar = {
            NavigationBar {
                NavigationBarItem(
                    selected = route == "workflows",
                    onClick = { nav.navigate("workflows") { launchSingleTop = true } },
                    icon = { Icon(Icons.Outlined.AutoAwesome, contentDescription = null) },
                    label = { Text("生成") },
                )
                NavigationBarItem(
                    selected = route == "settings",
                    onClick = { nav.navigate("settings") { launchSingleTop = true } },
                    icon = { Icon(Icons.Outlined.Settings, contentDescription = null) },
                    label = { Text("设置") },
                )
            }
        }
    ) { padding ->
        NavHost(
            navController = nav,
            startDestination = "workflows",
            modifier = Modifier.padding(padding),
        ) {
            composable("workflows") {
                WorkflowListScreen(
                    graph = graph,
                    onOpenSettings = { nav.navigate("settings") { launchSingleTop = true } },
                    onSelectWorkflow = { workflow ->
                        graph.selectedWorkflow.value = workflow
                    },
                )
            }
            composable("settings") {
                SettingsScreen(
                    graph = graph,
                    onSwitchConnection = {
                        graph.disconnect()
                    },
                )
            }
        }
    }
}
```

`AicoApp.kt` 用最终版本替换（删除 `ConnectedHome` 与 `switching`）：

```kotlin
package com.aico.mobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.aico.mobile.AppGraph
import com.aico.mobile.ui.pair.PairFlow
import com.aico.mobile.ui.theme.AicoBlack

@Composable
fun AicoApp(graph: AppGraph) {
    val active by graph.active.collectAsStateWithLifecycle()
    var ready by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        if (!ready) {
            graph.restore()
            ready = true
        }
    }

    when {
        !ready -> Box(
            Modifier.fillMaxSize().background(AicoBlack),
            contentAlignment = Alignment.Center,
        ) {
            CircularProgressIndicator(color = MaterialTheme.colorScheme.primary)
        }
        active == null -> PairFlow(graph, onConnected = {})
        else -> MainShell(graph)
    }
}
```

- [ ] **Step 2: 实现工作流列表**

`ui/comfy/WorkflowListScreen.kt`：

```kotlin
package com.aico.mobile.ui.comfy

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.aico.mobile.AppGraph
import com.aico.mobile.data.api.UnauthorizedException
import com.aico.mobile.data.dto.ComfyState
import com.aico.mobile.data.dto.WorkflowInfo
import com.aico.mobile.ui.components.StatusPill
import com.aico.mobile.ui.theme.AicoBlack
import com.aico.mobile.ui.theme.AicoCard
import com.aico.mobile.ui.theme.AicoDanger
import com.aico.mobile.ui.theme.AicoMuted
import com.aico.mobile.ui.theme.AicoSuccess
import com.aico.mobile.ui.theme.AicoText
import com.aico.mobile.ui.theme.AicoWarning
import kotlinx.coroutines.launch

private sealed interface ListState {
    data object Loading : ListState
    data class Error(val message: String) : ListState
    data class Ready(val comfy: ComfyState, val workflows: List<WorkflowInfo>) : ListState
}

@Composable
fun WorkflowListScreen(
    graph: AppGraph,
    onOpenSettings: () -> Unit,
    onSelectWorkflow: (WorkflowInfo) -> Unit,
) {
    val active by graph.active.collectAsStateWithLifecycle()
    val session = active ?: return
    val scope = rememberCoroutineScope()
    var state by remember { mutableStateOf<ListState>(ListState.Loading) }
    var query by rememberSaveable { mutableStateOf("") }

    suspend fun load() {
        state = try {
            val response = session.client.workflows()
            ListState.Ready(response.comfy, response.workflows)
        } catch (error: UnauthorizedException) {
            graph.markExpired()
            ListState.Error("连接已过期，请重新扫码")
        } catch (error: Exception) {
            ListState.Error(error.message ?: "无法读取工作流")
        }
    }

    LaunchedEffect(session.connection.id) {
        if (!session.supportsComfy) {
            state = ListState.Error("电脑端 Aico 版本过旧，请升级到 1.3.0 后使用生成功能")
        } else {
            load()
        }
    }

    Column(Modifier.fillMaxSize().background(AicoBlack)) {
        Row(
            Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text("生成", color = AicoText, style = MaterialTheme.typography.headlineMedium)
                Text(session.connection.name, color = AicoMuted, style = MaterialTheme.typography.bodySmall)
            }
            IconButton(onClick = { if (session.supportsComfy) scope.launch { load() } }) {
                Icon(Icons.Outlined.Refresh, contentDescription = "刷新", tint = AicoMuted)
            }
            IconButton(onClick = onOpenSettings) {
                Icon(Icons.Outlined.Settings, contentDescription = "设置", tint = AicoMuted)
            }
        }

        when (val current = state) {
            ListState.Loading -> Column(
                Modifier.fillMaxSize(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                CircularProgressIndicator(color = MaterialTheme.colorScheme.primary)
                Text("正在读取工作流…", color = AicoMuted, modifier = Modifier.padding(top = 12.dp))
            }
            is ListState.Error -> Column(
                Modifier.fillMaxSize().padding(24.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(current.message, color = AicoDanger)
                if (session.supportsComfy) {
                    TextButton(onClick = { scope.launch { load() } }) { Text("重试") }
                }
            }
            is ListState.Ready -> {
                ComfyStatus(current.comfy)
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    singleLine = true,
                    placeholder = { Text("搜索工作流、模型或文件夹") },
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp),
                )
                val filtered = current.workflows.filter {
                    query.isBlank() ||
                        it.name.contains(query, true) ||
                        it.folder.contains(query, true) ||
                        it.models.any { model -> model.contains(query, true) }
                }
                if (filtered.isEmpty()) {
                    Column(
                        Modifier.fillMaxSize(),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Text("没有匹配的工作流", color = AicoMuted)
                        Text(
                            "请先在电脑端 ComfyUI 的 workflows 目录准备工作流",
                            color = AicoMuted,
                            style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier.padding(top = 6.dp),
                        )
                    }
                } else {
                    LazyColumn(
                        Modifier.fillMaxSize().padding(horizontal = 20.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        filtered.groupBy { it.folder.ifBlank { "未分类" } }.forEach { (folder, items) ->
                            item(key = "folder-$folder") {
                                Text(
                                    folder,
                                    color = AicoMuted,
                                    style = MaterialTheme.typography.labelLarge,
                                    modifier = Modifier.padding(top = 12.dp, bottom = 2.dp),
                                )
                            }
                            items(items, key = { it.filename }) { workflow ->
                                WorkflowCard(workflow) { onSelectWorkflow(workflow) }
                            }
                        }
                        item { Column(Modifier.padding(bottom = 24.dp)) {} }
                    }
                }
            }
        }
    }
}

@Composable
private fun ComfyStatus(comfy: ComfyState) {
    val (label, color) = when (comfy.state) {
        "running", "external" -> "ComfyUI 运行中" to AicoSuccess
        "starting", "stopping" -> "ComfyUI 启动中" to AicoWarning
        "error" -> "ComfyUI 异常" to AicoDanger
        else -> "ComfyUI 未启动" to AicoMuted
    }
    Row(Modifier.padding(horizontal = 20.dp, vertical = 4.dp)) {
        StatusPill(label, color)
        if (comfy.detail.isNotBlank() && comfy.state == "error") {
            Text(
                comfy.detail,
                color = AicoMuted,
                style = MaterialTheme.typography.bodySmall,
                modifier = Modifier.padding(start = 8.dp),
            )
        }
    }
}

@Composable
private fun WorkflowCard(workflow: WorkflowInfo, onClick: () -> Unit) {
    val enabled = workflow.runnable
    Column(
        Modifier
            .fillMaxWidth()
            .background(AicoCard.copy(alpha = if (enabled) 1f else 0.5f), RoundedCornerShape(16.dp))
            .clickable(enabled = enabled, onClick = onClick)
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(workflow.name, color = AicoText, style = MaterialTheme.typography.titleSmall)
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            if (workflow.requiresMedia) StatusPill("需素材", AicoWarning)
            if (workflow.supportsResolution) StatusPill("可调分辨率", AicoSuccess)
            if (workflow.promptMode == "structured") StatusPill("结构化提示词", AicoMuted)
            if (workflow.kind == "video") StatusPill("视频", AicoMuted)
        }
        if (workflow.models.isNotEmpty()) {
            Text(
                workflow.models.take(2).joinToString(" · "),
                color = AicoMuted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        if (!enabled) {
            Text(
                workflow.runNote ?: "当前不可运行",
                color = AicoDanger,
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }
}
```

- [ ] **Step 3: 实现设置页**

`ui/settings/SettingsScreen.kt`：

```kotlin
package com.aico.mobile.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.aico.mobile.AppGraph
import com.aico.mobile.BuildConfig
import com.aico.mobile.ui.components.StatusPill
import com.aico.mobile.ui.theme.AicoBlack
import com.aico.mobile.ui.theme.AicoCard
import com.aico.mobile.ui.theme.AicoMuted
import com.aico.mobile.ui.theme.AicoSuccess
import com.aico.mobile.ui.theme.AicoText
import com.aico.mobile.ui.theme.AicoWarning

@Composable
fun SettingsScreen(graph: AppGraph, onSwitchConnection: () -> Unit) {
    val active by graph.active.collectAsStateWithLifecycle()
    val session = active ?: return
    Column(
        Modifier.fillMaxSize().background(AicoBlack).padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text("设置", color = AicoText, style = MaterialTheme.typography.headlineMedium)

        Column(
            Modifier.fillMaxWidth().background(AicoCard, RoundedCornerShape(16.dp)).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(session.connection.name, color = AicoText, style = MaterialTheme.typography.titleMedium)
                StatusPill(
                    if (session.connection.mode == "public") "公网" else "局域网",
                    if (session.connection.mode == "public") AicoMuted else AicoSuccess,
                )
            }
            Text(session.connection.baseUrl, color = AicoMuted, style = MaterialTheme.typography.bodySmall)
            if (session.connection.mode == "lan") {
                Text(
                    "局域网明文连接，仅在你信任的 Wi-Fi 下使用",
                    color = AicoWarning,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            Text(
                "协议 v${session.protocol} · " +
                    if (session.supportsComfy) "ComfyUI 可用" else "仅聊天（请升级电脑端）",
                color = AicoMuted,
                style = MaterialTheme.typography.bodySmall,
            )
            OutlinedButton(onClick = onSwitchConnection, modifier = Modifier.padding(top = 4.dp)) {
                Text("切换连接")
            }
        }

        Column(
            Modifier.fillMaxWidth().background(AicoCard, RoundedCornerShape(16.dp)).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text("手机连接步骤", color = AicoText, style = MaterialTheme.typography.titleSmall)
            Text("1. 电脑打开 Aico", color = AicoMuted, style = MaterialTheme.typography.bodySmall)
            Text("2. 设置 → 远程访问 → 开启", color = AicoMuted, style = MaterialTheme.typography.bodySmall)
            Text("3. 手机扫码或手动输入地址与配对码", color = AicoMuted, style = MaterialTheme.typography.bodySmall)
        }

        Text("Aico 手机版 ${BuildConfig.VERSION_NAME}", color = AicoMuted, style = MaterialTheme.typography.bodySmall)
    }
}
```

- [ ] **Step 4: 编译**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
./gradlew :app:assembleDebug --stacktrace
```

Expected: BUILD SUCCESSFUL。

- [ ] **Step 5: 模拟器验证**

1. 桌面 Aico 开启远程，ComfyUI 便携包路径已配置且 workflows 目录有工作流。
2. 模拟器连接 `10.0.2.2:4318`。
3. 预期：生成页显示 ComfyUI 状态、工作流分组列表、搜索可用；不可运行工作流置灰并显示原因。
4. 点设置 → 切换连接 → 回到配对页；重新连接成功。

- [ ] **Step 6: 提交（需用户确认）**

```bash
git add app/src/main/java/com/aico/mobile/ui
git commit -m "feat(android): show workflow list and settings"
```

### Task 6: 运行页（提示词、素材上传、进度、结果、保存分享）

**Files:**
- Create: `app/src/main/java/com/aico/mobile/ui/comfy/RunValidation.kt`
- Create: `app/src/main/java/com/aico/mobile/ui/comfy/RunScreen.kt`
- Create: `app/src/main/java/com/aico/mobile/ui/comfy/ResultViewer.kt`
- Create: `app/src/main/java/com/aico/mobile/data/dto/MessageExt.kt`
- Create: `app/src/main/java/com/aico/mobile/util/MediaSaver.kt`
- Create: `app/src/main/java/com/aico/mobile/util/ShareUtil.kt`
- Modify: `app/src/main/java/com/aico/mobile/ui/MainShell.kt`（加 `run` 路由）
- Test: `app/src/test/java/com/aico/mobile/RunValidationTest.kt`

**Interfaces:**
- Consumes: `ActiveSession.client`、`WorkflowInfo`、`RunRequest`、`RunEventParser`、`computeSize`。
- Produces: `validateRun(workflow, media): String?`、`RunScreen(graph, onBack)`、`ResultViewer(...)`、`saveToGallery(...)`、`shareAttachment(...)`、`Message.attachments()`。

- [ ] **Step 1: 写校验测试**

`RunValidationTest.kt`：

```kotlin
package com.aico.mobile

import com.aico.mobile.data.dto.Attachment
import com.aico.mobile.data.dto.MediaTargetInfo
import com.aico.mobile.data.dto.WorkflowInfo
import com.aico.mobile.ui.comfy.validateRun
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class RunValidationTest {
    private fun workflow(targets: List<MediaTargetInfo>) = WorkflowInfo(
        filename = "a.json",
        name = "A",
        requiresMedia = targets.isNotEmpty(),
        mediaTargets = targets,
        runnable = true,
    )

    private val imageTarget = MediaTargetInfo(nodeId = "3", title = "参考图", kind = "image", label = "参考图 #3")
    private val videoTarget = MediaTargetInfo(nodeId = "4", title = "参考视频", kind = "video", label = "参考视频 #4")

    @Test
    fun reports_missing_image_slot() {
        assertEquals(
            "还需要选择：参考图",
            validateRun(workflow(listOf(imageTarget)), emptyMap()),
        )
    }

    @Test
    fun blocks_video_slots() {
        assertEquals(
            "该工作流需要视频素材，请在桌面端运行",
            validateRun(workflow(listOf(videoTarget)), mapOf("4" to Attachment(id = "a1", kind = "video"))),
        )
    }

    @Test
    fun accepts_filled_image_slot() {
        assertNull(
            validateRun(
                workflow(listOf(imageTarget)),
                mapOf("3" to Attachment(id = "a1", kind = "image")),
            )
        )
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
./gradlew :app:testDebugUnitTest --tests "com.aico.mobile.RunValidationTest" --stacktrace
```

Expected: 编译失败，`validateRun` 不存在。

- [ ] **Step 3: 实现校验与消息附件扩展**

`RunValidation.kt`：

```kotlin
package com.aico.mobile.ui.comfy

import com.aico.mobile.data.dto.Attachment
import com.aico.mobile.data.dto.WorkflowInfo

fun validateRun(workflow: WorkflowInfo, media: Map<String, Attachment>): String? {
    if (workflow.mediaTargets.any { it.kind != "image" }) {
        return "该工作流需要视频素材，请在桌面端运行"
    }
    val missing = workflow.mediaTargets.filter { media[it.nodeId] == null }
    if (missing.isNotEmpty()) {
        return "还需要选择：" + missing.joinToString("、") { it.title.ifBlank { it.label } }
    }
    return null
}
```

`data/dto/MessageExt.kt`：

```kotlin
package com.aico.mobile.data.dto

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement

private val messageJson = Json { ignoreUnknownKeys = true }

fun Message.attachments(): List<Attachment> {
    val value = metadata["attachments"] ?: return emptyList()
    return runCatching {
        messageJson.decodeFromJsonElement<List<Attachment>>(value)
    }.getOrDefault(emptyList())
}
```

（不要添加额外未使用的方法。）

- [ ] **Step 4: 实现结果查看、保存与分享**

`util/MediaSaver.kt`：

```kotlin
package com.aico.mobile.util

import android.content.ContentValues
import android.content.Context
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import com.aico.mobile.data.api.AicoClient
import com.aico.mobile.data.dto.Attachment
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

suspend fun saveToGallery(context: Context, client: AicoClient, attachment: Attachment): Uri =
    withContext(Dispatchers.IO) {
        val bytes = client.downloadAttachment(attachment.id)
        val mime = attachment.mime.ifBlank {
            if (attachment.kind == "video") "video/mp4" else "image/png"
        }
        val collection = if (attachment.kind == "video") {
            MediaStore.Video.Media.EXTERNAL_CONTENT_URI
        } else {
            MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        }
        val name = attachment.name
            .substringAfterLast('/')
            .substringAfterLast('\\')
            .ifBlank { "aico-${attachment.id}" }
        if (Build.VERSION.SDK_INT >= 29) {
            val values = ContentValues().apply {
                put(MediaStore.MediaColumns.DISPLAY_NAME, name)
                put(MediaStore.MediaColumns.MIME_TYPE, mime)
                put(
                    MediaStore.MediaColumns.RELATIVE_PATH,
                    if (attachment.kind == "video") "Movies/Aico" else "Pictures/Aico",
                )
                put(MediaStore.MediaColumns.IS_PENDING, 1)
            }
            val resolver = context.contentResolver
            val uri = resolver.insert(collection, values) ?: error("无法创建媒体文件")
            resolver.openOutputStream(uri)?.use { it.write(bytes) } ?: error("无法写入媒体文件")
            values.clear()
            values.put(MediaStore.MediaColumns.IS_PENDING, 0)
            resolver.update(uri, values, null, null)
            return@withContext uri
        }
        val directory = File(
            Environment.getExternalStoragePublicDirectory(
                if (attachment.kind == "video") Environment.DIRECTORY_MOVIES else Environment.DIRECTORY_PICTURES
            ),
            "Aico",
        ).apply { mkdirs() }
        val file = File(directory, name)
        file.writeBytes(bytes)
        MediaScannerConnection.scanFile(context, arrayOf(file.absolutePath), arrayOf(mime), null)
        Uri.fromFile(file)
    }
```

`util/ShareUtil.kt`：

```kotlin
package com.aico.mobile.util

import android.content.Context
import android.content.Intent
import androidx.core.content.FileProvider
import com.aico.mobile.data.api.AicoClient
import com.aico.mobile.data.dto.Attachment
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

suspend fun shareAttachment(context: Context, client: AicoClient, attachment: Attachment): Intent =
    withContext(Dispatchers.IO) {
        val bytes = client.downloadAttachment(attachment.id)
        val directory = File(context.cacheDir, "shared").apply { mkdirs() }
        val safeName = attachment.name
            .substringAfterLast('/')
            .substringAfterLast('\\')
            .ifBlank { attachment.id }
        val file = File(directory, safeName)
        file.writeBytes(bytes)
        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            file,
        )
        Intent(Intent.ACTION_SEND).apply {
            type = attachment.mime.ifBlank { if (attachment.kind == "video") "video/*" else "image/*" }
            putExtra(Intent.EXTRA_STREAM, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
    }
```

`ui/comfy/ResultViewer.kt`：

```kotlin
package com.aico.mobile.ui.comfy

import android.content.Intent
import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.core.content.ContextCompat
import androidx.media3.common.MediaItem
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.ProgressiveMediaSource
import androidx.media3.ui.PlayerView
import coil3.compose.AsyncImage
import coil3.network.httpHeaders
import coil3.request.ImageRequest
import com.aico.mobile.data.api.AicoClient
import com.aico.mobile.data.dto.Attachment
import com.aico.mobile.util.saveToGallery
import com.aico.mobile.util.shareAttachment
import kotlinx.coroutines.launch
import okhttp3.Headers

@Composable
fun ResultViewer(
    attachments: List<Attachment>,
    startIndex: Int,
    client: AicoClient,
    onDismiss: () -> Unit,
) {
    if (attachments.isEmpty()) return
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val savePermission = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { granted ->
        Toast.makeText(
            context,
            if (granted) "已授予权限，请再点一次保存" else "需要存储权限才能保存",
            Toast.LENGTH_SHORT,
        ).show()
    }
    val pager = rememberPagerState(initialPage = startIndex.coerceIn(0, attachments.lastIndex)) {
        attachments.size
    }
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Column(Modifier.fillMaxSize().background(Color.Black)) {
            HorizontalPager(state = pager, modifier = Modifier.weight(1f)) { index ->
                val item = attachments[index]
                if (item.kind == "video") {
                    VideoPlayer(
                        url = client.attachmentUrl(item.id),
                        session = client.session,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    AsyncImage(
                        model = ImageRequest.Builder(context)
                            .data(client.attachmentUrl(item.id))
                            .httpHeaders(
                                Headers.Builder()
                                    .add("Authorization", "Bearer ${client.session}")
                                    .build()
                            )
                            .build(),
                        contentDescription = item.name,
                        modifier = Modifier.fillMaxSize(),
                    )
                }
            }
            Row(
                Modifier.fillMaxWidth().padding(16.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedButton(
                    onClick = {
                        val item = attachments[pager.currentPage]
                        val needsPermission = Build.VERSION.SDK_INT <= 28 &&
                            ContextCompat.checkSelfPermission(
                                context,
                                Manifest.permission.WRITE_EXTERNAL_STORAGE,
                            ) != PackageManager.PERMISSION_GRANTED
                        if (needsPermission) {
                            savePermission.launch(Manifest.permission.WRITE_EXTERNAL_STORAGE)
                        } else {
                            scope.launch {
                                runCatching { saveToGallery(context, client, item) }
                                    .onSuccess { Toast.makeText(context, "已保存到相册", Toast.LENGTH_SHORT).show() }
                                    .onFailure { Toast.makeText(context, it.message ?: "保存失败", Toast.LENGTH_SHORT).show() }
                            }
                        }
                    }
                ) { Text("保存到相册") }
                OutlinedButton(
                    onClick = {
                        val item = attachments[pager.currentPage]
                        scope.launch {
                            runCatching { shareAttachment(context, client, item) }
                                .onSuccess { context.startActivity(Intent.createChooser(it, "分享")) }
                                .onFailure { Toast.makeText(context, it.message ?: "分享失败", Toast.LENGTH_SHORT).show() }
                        }
                    }
                ) { Text("分享") }
                TextButton(onClick = onDismiss) { Text("关闭") }
            }
        }
    }
}

@Composable
private fun VideoPlayer(url: String, session: String, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val exo = remember {
        ExoPlayer.Builder(context).build()
    }
    LaunchedEffect(url) {
        val source = ProgressiveMediaSource.Factory(
            DefaultHttpDataSource.Factory().setDefaultRequestProperties(
                mapOf("Authorization" to "Bearer $session")
            )
        ).createMediaSource(MediaItem.fromUri(url))
        exo.setMediaSource(source)
        exo.prepare()
        exo.playWhenReady = true
    }
    DisposableEffect(Unit) {
        onDispose { exo.release() }
    }
    AndroidView(
        factory = { PlayerView(it).apply { this.player = exo } },
        modifier = modifier,
    )
}
```

- [ ] **Step 5: 实现运行页**

`RunScreen.kt`（完整文件）：

```kotlin
package com.aico.mobile.ui.comfy

import android.Manifest
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.OpenableColumns
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ArrowBack
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import coil3.compose.AsyncImage
import coil3.network.httpHeaders
import coil3.request.ImageRequest
import com.aico.mobile.AppGraph
import com.aico.mobile.data.api.RunEvent
import com.aico.mobile.data.api.RunEventParser
import com.aico.mobile.data.api.UnauthorizedException
import com.aico.mobile.data.dto.Attachment
import com.aico.mobile.data.dto.MediaRef
import com.aico.mobile.data.dto.RunRequest
import com.aico.mobile.data.dto.WorkflowInfo
import com.aico.mobile.data.dto.attachments
import com.aico.mobile.ui.components.LoadingOverlay
import com.aico.mobile.ui.components.StatusPill
import com.aico.mobile.ui.theme.AicoBlack
import com.aico.mobile.ui.theme.AicoCard
import com.aico.mobile.ui.theme.AicoDanger
import com.aico.mobile.ui.theme.AicoMuted
import com.aico.mobile.ui.theme.AicoSuccess
import com.aico.mobile.ui.theme.AicoText
import com.aico.mobile.ui.theme.AicoWarning
import com.aico.mobile.util.AspectRatios
import com.aico.mobile.util.MegapixelOptions
import com.aico.mobile.util.computeSize
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.Headers
import java.io.IOException

private sealed interface RunUiState {
    data object Editing : RunUiState
    data object Submitting : RunUiState
    data class Running(
        val runId: String,
        val stage: String,
        val queue: Int? = null,
        val elapsedMs: Long = 0,
    ) : RunUiState
    data class Done(val attachments: List<Attachment>) : RunUiState
    data class Failed(val message: String) : RunUiState
}

@Composable
fun RunScreen(graph: AppGraph, onBack: () -> Unit) {
    val active by graph.active.collectAsStateWithLifecycle()
    val session = active ?: return
    val workflowState by graph.selectedWorkflow.collectAsStateWithLifecycle()
    val workflow = workflowState ?: return
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val scope = rememberCoroutineScope()

    var prompt by rememberSaveable { mutableStateOf("") }
    var negative by rememberSaveable { mutableStateOf("") }
    var ratioLabel by rememberSaveable {
        mutableStateOf(workflow.resolution?.currentRatio ?: "1:1")
    }
    var megapixels by rememberSaveable {
        mutableStateOf(workflow.resolution?.currentMegapixels ?: 1.0)
    }
    val media = remember { mutableStateMapOf<String, Attachment>() }
    var conversationId by rememberSaveable { mutableStateOf<String?>(null) }
    var pendingSlot by remember { mutableStateOf<String?>(null) }
    var uploadingSlot by remember { mutableStateOf<String?>(null) }
    var uploadProgress by remember { mutableFloatStateOf(0f) }
    var ui by remember { mutableStateOf<RunUiState>(RunUiState.Editing) }
    var error by remember { mutableStateOf<String?>(null) }
    var artifacts by remember { mutableStateOf<List<Attachment>>(emptyList()) }
    var viewing by remember { mutableStateOf<Pair<List<Attachment>, Int>?>(null) }
    var tick by remember { mutableIntStateOf(0) }

    suspend fun ensureConversation(): String {
        conversationId?.let { return it }
        val created = session.client.createConversation()
        conversationId = created.id
        return created.id
    }

    val picker = rememberLauncherForActivityResult(
        ActivityResultContracts.PickVisualMedia()
    ) { uri: Uri? ->
        val slot = pendingSlot
        pendingSlot = null
        if (uri == null || slot == null) return@rememberLauncherForActivityResult
        scope.launch {
            uploadingSlot = slot
            uploadProgress = 0f
            try {
                val (bytes, mime, name) = withContext(Dispatchers.IO) {
                    val resolver = context.contentResolver
                    val mime = resolver.getType(uri) ?: "image/jpeg"
                    val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                        ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
                        ?: "image"
                    val bytes = resolver.openInputStream(uri)?.use { it.readBytes() }
                        ?: error("无法读取图片")
                    Triple(bytes, mime, name)
                }
                require(bytes.size <= 20 * 1024 * 1024) { "图片不能超过 20MB" }
                require(mime.startsWith("image/")) { "请选择图片" }
                val conversation = ensureConversation()
                val uploaded = session.client.uploadImage(
                    conversationId = conversation,
                    bytes = bytes,
                    mime = mime,
                    name = name,
                ) { sent, total ->
                    uploadProgress = if (total > 0) sent.toFloat() / total else 0f
                }
                media[slot] = uploaded
            } catch (exception: Exception) {
                error = exception.message ?: "上传失败"
            } finally {
                uploadingSlot = null
                uploadProgress = 0f
            }
        }
    }

    fun submit() {
        val problem = validateRun(workflow, media)
        if (problem != null) {
            error = problem
            return
        }
        scope.launch {
            ui = RunUiState.Submitting
            artifacts = emptyList()
            try {
                val conversation = ensureConversation()
                val refs = workflow.mediaTargets.mapNotNull { target ->
                    media[target.nodeId]?.let { MediaRef(attachmentId = it.id, slot = target.nodeId) }
                }
                val ratio = AspectRatios.firstOrNull { it.label == ratioLabel } ?: AspectRatios.first()
                val request = RunRequest(
                    conversationId = conversation,
                    filename = workflow.filename,
                    prompt = prompt.trim(),
                    negativePrompt = negative.trim().ifEmpty { null },
                    aspectRatio = if (workflow.supportsResolution) ratio.label else null,
                    megapixels = if (workflow.supportsResolution) megapixels else null,
                    attachmentIds = refs.mapNotNull { it.attachmentId },
                    media = refs,
                )
                val response = session.client.run(request)
                ui = RunUiState.Running(response.runId, "已提交")
                tick = 0
            } catch (exception: UnauthorizedException) {
                graph.markExpired()
                ui = RunUiState.Failed("连接已过期，请重新扫码")
            } catch (exception: Exception) {
                ui = RunUiState.Failed(exception.message ?: "提交失败")
            }
        }
    }

    LaunchedEffect(ui is RunUiState.Running) {
        while (ui is RunUiState.Running) {
            delay(1000)
            tick += 1
        }
    }

    LaunchedEffect(lifecycleOwner, (ui as? RunUiState.Running)?.runId) {
        val runId = (ui as? RunUiState.Running)?.runId ?: return@LaunchedEffect
        var since = 0
        var failures = 0
        lifecycleOwner.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (true) {
            val response = try {
                session.client.events(runId, since)
            } catch (exception: UnauthorizedException) {
                graph.markExpired()
                ui = RunUiState.Failed("连接已过期，请重新扫码")
                break
            } catch (exception: IOException) {
                failures += 1
                if (failures >= 20) {
                    ui = RunUiState.Failed(exception.message ?: "网络中断")
                    break
                }
                delay(minOf(5000L, 1000L * failures))
                continue
            }
            failures = 0
            since = response.next
            for (raw in response.events) {
                when (val event = RunEventParser.parse(raw)) {
                    is RunEvent.Status -> {
                        val running = ui as? RunUiState.Running
                        if (running != null) ui = running.copy(stage = event.message)
                    }
                    is RunEvent.Generation -> {
                        val running = ui as? RunUiState.Running
                        if (running != null) {
                            val stage = when (event.phase) {
                                "queued" -> "排队中"
                                "running" -> "生成中"
                                "done" -> "收尾"
                                else -> event.phase
                            }
                            ui = running.copy(
                                stage = stage,
                                queue = event.queuePosition,
                                elapsedMs = event.elapsedMs ?: running.elapsedMs,
                            )
                        }
                    }
                    is RunEvent.Artifact -> {
                        artifacts = (artifacts + event.attachments).distinctBy { it.id }
                    }
                    is RunEvent.Done -> {
                        val list = event.assistant.attachments().ifEmpty { artifacts }
                        ui = RunUiState.Done(list)
                        artifacts = list
                    }
                    is RunEvent.Error -> ui = RunUiState.Failed(event.message.ifBlank { "运行失败" })
                    is RunEvent.Cancelled -> ui = RunUiState.Failed("已取消")
                    else -> Unit
                }
            }
            if (response.finished) break
            delay(1200)
            }
        }
    }

    val running = ui as? RunUiState.Running
    val locked = ui is RunUiState.Submitting || running != null || uploadingSlot != null

    Column(Modifier.fillMaxSize().background(AicoBlack)) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack, enabled = !locked) {
                Icon(Icons.Outlined.ArrowBack, contentDescription = "返回", tint = AicoText)
            }
            Column(Modifier.weight(1f)) {
                Text(workflow.name, color = AicoText, style = MaterialTheme.typography.titleMedium)
                Text(workflow.folder, color = AicoMuted, style = MaterialTheme.typography.bodySmall)
            }
        }

        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            if (workflow.promptMode == "structured") {
                Text("此工作流使用结构化提示词，运行时沿用保存的提示词。", color = AicoWarning)
            } else if (workflow.promptMode == "simple") {
                OutlinedTextField(
                    value = prompt,
                    onValueChange = { prompt = it.take(6000) },
                    label = { Text("提示词") },
                    placeholder = { Text("描述画面；留空则沿用工作流默认值") },
                    minLines = 3,
                    enabled = !locked,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (workflow.hasNegative) {
                    OutlinedTextField(
                        value = negative,
                        onValueChange = { negative = it.take(2000) },
                        label = { Text("负面提示词") },
                        minLines = 2,
                        enabled = !locked,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }

            if (workflow.mediaTargets.isNotEmpty()) {
                Text("参考素材", color = AicoText, style = MaterialTheme.typography.titleSmall)
                workflow.mediaTargets.forEach { target ->
                    val current = media[target.nodeId]
                    val isVideo = target.kind != "image"
                    Row(
                        Modifier.fillMaxWidth()
                            .background(AicoCard, RoundedCornerShape(16.dp))
                            .clickable(enabled = !locked && !isVideo) {
                                pendingSlot = target.nodeId
                                picker.launch(
                                    PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)
                                )
                            }
                            .padding(14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            Modifier.size(56.dp).background(AicoBlack, RoundedCornerShape(10.dp)),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (current != null) {
                                AsyncImage(
                                    model = ImageRequest.Builder(context)
                                        .data(session.client.attachmentUrl(current.id))
                                        .httpHeaders(
                                            Headers.Builder()
                                                .add("Authorization", "Bearer ${session.client.session}")
                                                .build()
                                        )
                                        .build(),
                                    contentDescription = null,
                                    modifier = Modifier.size(56.dp),
                                )
                            } else {
                                Text(if (isVideo) "视频" else "图片", color = AicoMuted)
                            }
                        }
                        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                            Text(target.title.ifBlank { target.label }, color = AicoText)
                            Text(
                                if (isVideo) "视频素材请在桌面端运行" else if (current == null) "点击选择图片" else current.name,
                                color = if (isVideo) AicoDanger else AicoMuted,
                                style = MaterialTheme.typography.bodySmall,
                            )
                            if (uploadingSlot == target.nodeId) {
                                LinearProgressIndicator(
                                    progress = { uploadProgress },
                                    modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                                )
                            }
                        }
                        if (current != null && !locked) {
                            TextButton(onClick = { media.remove(target.nodeId) }) { Text("移除") }
                        }
                    }
                }
            }

            if (workflow.supportsResolution) {
                Text("输出尺寸", color = AicoText, style = MaterialTheme.typography.titleSmall)
                Row(
                    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    AspectRatios.forEach { ratio ->
                        FilterChip(
                            selected = ratio.label == ratioLabel,
                            onClick = { ratioLabel = ratio.label },
                            enabled = !locked,
                            label = { Text(ratio.label) },
                        )
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    MegapixelOptions.forEach { option ->
                        FilterChip(
                            selected = option == megapixels,
                            onClick = { megapixels = option },
                            enabled = !locked,
                            label = { Text("${option}MP") },
                        )
                    }
                }
                val ratio = AspectRatios.firstOrNull { it.label == ratioLabel } ?: AspectRatios.first()
                val (width, height) = computeSize(
                    ratio,
                    megapixels,
                    workflow.resolution?.multiple ?: 64,
                )
                Text("$width × $height", color = AicoMuted, style = MaterialTheme.typography.bodySmall)
            }

            if (ui is RunUiState.Editing || ui is RunUiState.Failed) {
                Button(
                    onClick = { submit() },
                    enabled = !locked,
                    modifier = Modifier.fillMaxWidth().height(52.dp),
                ) { Text("运行工作流") }
            }

            when (val current = ui) {
                RunUiState.Submitting -> Row(
                    Modifier.fillMaxWidth().background(AicoCard, RoundedCornerShape(16.dp)).padding(16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    CircularProgressIndicator(Modifier.size(22.dp), strokeWidth = 2.dp)
                    Text("正在提交…", color = AicoText, modifier = Modifier.padding(start = 12.dp))
                }
                is RunUiState.Running -> Column(
                    Modifier.fillMaxWidth().background(AicoCard, RoundedCornerShape(16.dp)).padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        StatusPill("运行中", AicoSuccess)
                        Text(current.stage, color = AicoText, modifier = Modifier.padding(start = 10.dp))
                    }
                    if (current.queue != null) {
                        Text("排队位次：${current.queue}", color = AicoMuted, style = MaterialTheme.typography.bodySmall)
                    }
                    val elapsed = if (current.elapsedMs > 0) current.elapsedMs else tick * 1000L
                    Text("已用时 ${elapsed / 1000} 秒", color = AicoMuted, style = MaterialTheme.typography.bodySmall)
                    LinearProgressIndicator(Modifier.fillMaxWidth())
                    OutlinedButton(
                        onClick = {
                            scope.launch {
                                runCatching { session.client.cancel(current.runId) }
                            }
                        }
                    ) { Text("取消") }
                }
                is RunUiState.Done -> Column(
                    Modifier.fillMaxWidth().background(AicoCard, RoundedCornerShape(16.dp)).padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        StatusPill("完成", AicoSuccess)
                        Text("${current.attachments.size} 个结果", color = AicoText, modifier = Modifier.padding(start = 10.dp))
                    }
                    if (current.attachments.isEmpty()) {
                        Text("结果已写入 Aico 会话，请在对话中查看。", color = AicoMuted)
                    } else {
                        current.attachments.chunked(2).forEach { rowItems ->
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                rowItems.forEach { item ->
                                    val index = current.attachments.indexOf(item)
                                    Box(
                                        Modifier.weight(1f).height(150.dp)
                                            .background(AicoBlack, RoundedCornerShape(12.dp))
                                            .clickable {
                                                viewing = current.attachments to index
                                            },
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        if (item.kind == "video") {
                                            Text("视频", color = AicoMuted)
                                        } else {
                                            AsyncImage(
                                                model = ImageRequest.Builder(context)
                                                    .data(session.client.attachmentUrl(item.id))
                                                    .httpHeaders(
                                                        Headers.Builder()
                                                            .add("Authorization", "Bearer ${session.client.session}")
                                                            .build()
                                                    )
                                                    .build(),
                                                contentDescription = item.name,
                                                modifier = Modifier.fillMaxSize(),
                                            )
                                        }
                                    }
                                }
                                if (rowItems.size == 1) {
                                    Box(Modifier.weight(1f))
                                }
                            }
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Button(
                            onClick = {
                                ui = RunUiState.Editing
                                artifacts = emptyList()
                            }
                        ) { Text("再次运行") }
                        if (current.attachments.isNotEmpty()) {
                            OutlinedButton(onClick = { viewing = current.attachments to 0 }) {
                                Text("查看结果")
                            }
                        }
                    }
                }
                is RunUiState.Failed -> Column(
                    Modifier.fillMaxWidth().background(AicoCard, RoundedCornerShape(16.dp)).padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    StatusPill("失败", AicoDanger)
                    Text(current.message, color = AicoMuted)
                    Button(onClick = { ui = RunUiState.Editing }) { Text("返回编辑") }
                }
                RunUiState.Editing -> Unit
            }

            if (artifacts.isNotEmpty() && ui is RunUiState.Running) {
                Text("生成中的结果", color = AicoText, style = MaterialTheme.typography.titleSmall)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    artifacts.filter { it.kind == "image" }.take(4).forEach { item ->
                        AsyncImage(
                            model = ImageRequest.Builder(context)
                                .data(session.client.attachmentUrl(item.id))
                                .httpHeaders(
                                    Headers.Builder()
                                        .add("Authorization", "Bearer ${session.client.session}")
                                        .build()
                                )
                                .build(),
                            contentDescription = item.name,
                            modifier = Modifier.size(72.dp),
                        )
                    }
                }
            }
            Box(Modifier.height(24.dp))
        }
    }

    if (ui is RunUiState.Submitting) LoadingOverlay("正在提交…")
    error?.let {
        AlertDialog(
            onDismissRequest = { error = null },
            containerColor = AicoCard,
            title = { Text("无法运行", color = AicoText) },
            text = { Text(it, color = AicoMuted) },
            confirmButton = { TextButton(onClick = { error = null }) { Text("知道了") } },
        )
    }
    viewing?.let { (list, index) ->
        ResultViewer(
            attachments = list,
            startIndex = index,
            client = session.client,
            onDismiss = { viewing = null },
        )
    }
}
```

- [ ] **Step 6: 主界面接入运行页**

`ui/MainShell.kt` 中：

```kotlin
            composable("workflows") {
                WorkflowListScreen(
                    graph = graph,
                    onOpenSettings = { nav.navigate("settings") { launchSingleTop = true } },
                    onSelectWorkflow = { workflow ->
                        graph.selectedWorkflow.value = workflow
                        nav.navigate("run")
                    },
                )
            }
            composable("run") {
                RunScreen(graph = graph, onBack = { nav.popBackStack() })
            }
```

底部导航在 `run` 路由隐藏：

```kotlin
        bottomBar = {
            if (route != "run") {
                NavigationBar { /* 生成 / 设置 */ }
            }
        }
```

导入 `com.aico.mobile.ui.comfy.RunScreen`。

- [ ] **Step 7: 运行测试**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
./gradlew :app:testDebugUnitTest --tests "com.aico.mobile.RunValidationTest" :app:assembleDebug --stacktrace
```

Expected: PASS + BUILD SUCCESSFUL。

- [ ] **Step 8: 模拟器端到端**

1. 桌面 Aico 开启远程，ComfyUI 可用。
2. 选择一个文生图工作流，填写提示词，运行。
3. 预期：显示排队/生成阶段、耗时、取消按钮；完成后显示结果图；全屏查看、保存到相册、分享成功。
4. 选一个需素材的工作流，从相册选图上传，运行成功。
5. 选一个含视频槽的工作流，运行按钮提示“请在桌面端运行”。

- [ ] **Step 9: 提交（需用户确认）**

```bash
git add app/src/main/java/com/aico/mobile/ui app/src/main/java/com/aico/mobile/data/dto app/src/main/java/com/aico/mobile/util app/src/test
git commit -m "feat(android): run ComfyUI workflows and view results"
```

### Task 7: 对话列表、聊天、审批与发图

**Files:**
- Create: `app/src/main/java/com/aico/mobile/ui/chat/ConversationListScreen.kt`
- Create: `app/src/main/java/com/aico/mobile/ui/chat/ChatScreen.kt`
- Modify: `app/src/main/java/com/aico/mobile/ui/MainShell.kt`（加对话 tab 与 `chat/{id}` 路由）
- Test: `app/src/test/java/com/aico/mobile/MessageExtTest.kt`

**Interfaces:**
- Consumes: `ActiveSession.client.conversations/messages/createConversation/sendMessage/uploadImage/events/approve/cancel`、`Message.attachments()`、`ResultViewer`。
- Produces: `ConversationListScreen(graph, onOpenChat)`、`ChatScreen(graph, conversationId, onBack)`。
- Produces: 底部导航三项（生成 / 对话 / 设置），聊天详情页隐藏底栏。

- [ ] **Step 1: 写失败测试**

`MessageExtTest.kt`：

```kotlin
package com.aico.mobile

import com.aico.mobile.data.dto.Message
import com.aico.mobile.data.dto.attachments
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class MessageExtTest {
    @Test
    fun parses_attachments_from_metadata() {
        val message = Message(
            id = "m1",
            metadata = buildJsonObject {
                put(
                    "attachments",
                    buildJsonArray {
                        add(
                            buildJsonObject {
                                put("id", "a1")
                                put("kind", "image")
                                put("name", "x.png")
                            }
                        )
                    },
                )
            },
        )
        assertEquals("a1", message.attachments().single().id)
    }

    @Test
    fun missing_metadata_is_empty() {
        assertTrue(Message(id = "m1").attachments().isEmpty())
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
./gradlew :app:testDebugUnitTest --tests "com.aico.mobile.MessageExtTest" --stacktrace
```

Expected: PASS（`MessageExt.kt` 在 Task 6 已创建，此测试锁定附件解析行为）。

- [ ] **Step 3: 实现对话列表**

`ui/chat/ConversationListScreen.kt`：

```kotlin
package com.aico.mobile.ui.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import com.aico.mobile.AppGraph
import com.aico.mobile.data.api.UnauthorizedException
import com.aico.mobile.data.dto.Conversation
import com.aico.mobile.ui.theme.AicoBlack
import com.aico.mobile.ui.theme.AicoCard
import com.aico.mobile.ui.theme.AicoDanger
import com.aico.mobile.ui.theme.AicoMuted
import com.aico.mobile.ui.theme.AicoText
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@Composable
fun ConversationListScreen(graph: AppGraph, onOpenChat: (String) -> Unit) {
    val active by graph.active.collectAsStateWithLifecycle()
    val session = active ?: return
    val lifecycleOwner = LocalLifecycleOwner.current
    val scope = rememberCoroutineScope()
    var conversations by remember { mutableStateOf<List<Conversation>>(emptyList()) }
    var loading by remember { mutableStateOf(true) }
    var error by remember { mutableStateOf<String?>(null) }
    var query by rememberSaveable { mutableStateOf("") }

    suspend fun load() {
        try {
            conversations = session.client.conversations()
            error = null
        } catch (exception: UnauthorizedException) {
            graph.markExpired()
            error = "连接已过期，请重新扫码"
        } catch (exception: Exception) {
            error = exception.message ?: "读取会话失败"
        } finally {
            loading = false
        }
    }

    LaunchedEffect(lifecycleOwner, session.connection.id) {
        lifecycleOwner.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (true) {
                load()
                delay(5000)
            }
        }
    }

    Column(Modifier.fillMaxSize().background(AicoBlack)) {
        Row(
            Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text("对话", color = AicoText, style = MaterialTheme.typography.headlineMedium)
                Text("与 Aico 聊天，工作流结果也会出现在这里", color = AicoMuted, style = MaterialTheme.typography.bodySmall)
            }
            IconButton(
                onClick = {
                    scope.launch {
                        runCatching { session.client.createConversation() }
                            .onSuccess { onOpenChat(it.id) }
                            .onFailure { error = it.message ?: "新建会话失败" }
                    }
                }
            ) {
                Icon(Icons.Outlined.Add, contentDescription = "新建会话", tint = AicoMuted)
            }
        }

        val filtered = conversations.filter {
            query.isBlank() ||
                it.title.contains(query, true) ||
                it.lastMessage.contains(query, true)
        }
        if (!loading && error == null && conversations.isNotEmpty()) {
            OutlinedTextField(
                value = query,
                onValueChange = { query = it },
                singleLine = true,
                placeholder = { Text("搜索对话") },
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp),
            )
        }

        when {
            loading -> Column(
                Modifier.fillMaxSize(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                CircularProgressIndicator(color = MaterialTheme.colorScheme.primary)
            }
            error != null && conversations.isEmpty() -> Column(
                Modifier.fillMaxSize().padding(24.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Text(error!!, color = AicoDanger)
                TextButton(onClick = { scope.launch { load() } }) { Text("重试") }
            }
            filtered.isEmpty() -> Column(
                Modifier.fillMaxSize(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Text(if (query.isBlank()) "还没有对话" else "没有匹配的对话", color = AicoMuted)
                if (query.isBlank()) {
                    TextButton(
                        onClick = {
                            scope.launch {
                                runCatching { session.client.createConversation() }
                                    .onSuccess { onOpenChat(it.id) }
                                    .onFailure { error = it.message ?: "新建会话失败" }
                            }
                        }
                    ) {
                        Text("新建对话")
                    }
                }
            }
            else -> LazyColumn(
                Modifier.fillMaxSize().padding(horizontal = 16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(filtered, key = { it.id }) { conversation ->
                    Row(
                        Modifier.fillMaxWidth()
                            .background(AicoCard, RoundedCornerShape(16.dp))
                            .clickable { onOpenChat(conversation.id) }
                            .padding(14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text(
                                conversation.title.ifBlank { "新对话" },
                                color = AicoText,
                                style = MaterialTheme.typography.titleSmall,
                            )
                            Text(
                                conversation.lastMessage.ifBlank { "暂无消息" }.replace('\n', ' ').take(60),
                                color = AicoMuted,
                                style = MaterialTheme.typography.bodySmall,
                            )
                        }
                        Text(
                            formatTime(conversation.lastMessageAt ?: conversation.updatedAt),
                            color = AicoMuted,
                            style = MaterialTheme.typography.labelSmall,
                        )
                    }
                }
                item { Column(Modifier.padding(bottom = 20.dp)) {} }
            }
        }
    }
}

private fun formatTime(ms: Long): String {
    if (ms <= 0) return ""
    return SimpleDateFormat("MM-dd HH:mm", Locale.CHINA).format(Date(ms))
}
```

- [ ] **Step 4: 实现聊天页**

`ui/chat/ChatScreen.kt`：

```kotlin
package com.aico.mobile.ui.chat

import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AddPhotoAlternate
import androidx.compose.material.icons.outlined.ArrowBack
import androidx.compose.material.icons.outlined.Send
import androidx.compose.material.icons.outlined.StopCircle
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import coil3.compose.AsyncImage
import coil3.network.httpHeaders
import coil3.request.ImageRequest
import okhttp3.Headers
import com.aico.mobile.ActiveSession
import com.aico.mobile.AppGraph
import com.aico.mobile.data.api.RunEvent
import com.aico.mobile.data.api.RunEventParser
import com.aico.mobile.data.api.UnauthorizedException
import com.aico.mobile.data.dto.Attachment
import com.aico.mobile.data.dto.Message
import com.aico.mobile.data.dto.attachments
import com.aico.mobile.ui.comfy.ResultViewer
import com.aico.mobile.ui.theme.AicoBlack
import com.aico.mobile.ui.theme.AicoCard
import com.aico.mobile.ui.theme.AicoDanger
import com.aico.mobile.ui.theme.AicoMuted
import com.aico.mobile.ui.theme.AicoPrimary
import com.aico.mobile.ui.theme.AicoText
import com.aico.mobile.ui.theme.AicoWarning
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.IOException

@Composable
fun ChatScreen(graph: AppGraph, conversationId: String, onBack: () -> Unit) {
    val active by graph.active.collectAsStateWithLifecycle()
    val session = active ?: return
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()

    var messages by remember { mutableStateOf<List<Message>>(emptyList()) }
    var loading by remember { mutableStateOf(true) }
    var input by rememberSaveable { mutableStateOf("") }
    var pendingImages by remember { mutableStateOf<List<Uri>>(emptyList()) }
    var sending by remember { mutableStateOf(false) }
    var currentRunId by remember { mutableStateOf<String?>(null) }
    var streaming by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    var viewing by remember { mutableStateOf<Pair<List<Attachment>, Int>?>(null) }
    val approvals = remember { mutableStateMapOf<String, RunEvent.ApprovalRequested>() }

    suspend fun refresh() {
        try {
            messages = session.client.messages(conversationId)
        } catch (exception: UnauthorizedException) {
            graph.markExpired()
            error = "连接已过期，请重新扫码"
        } catch (exception: Exception) {
            error = exception.message ?: "读取消息失败"
        } finally {
            loading = false
        }
    }

    LaunchedEffect(lifecycleOwner, conversationId) {
        lifecycleOwner.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            refresh()
            while (true) {
                delay(3000)
                if (currentRunId == null) refresh()
            }
        }
    }

    LaunchedEffect(lifecycleOwner, currentRunId) {
        val runId = currentRunId ?: return@LaunchedEffect
        var since = 0
        var failures = 0
        lifecycleOwner.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (true) {
            val response = try {
                session.client.events(runId, since)
            } catch (exception: UnauthorizedException) {
                graph.markExpired()
                error = "连接已过期，请重新扫码"
                currentRunId = null
                break
            } catch (exception: IOException) {
                failures += 1
                if (failures >= 20) {
                    error = exception.message ?: "网络中断"
                    currentRunId = null
                    break
                }
                delay(minOf(5000L, 1000L * failures))
                continue
            }
            failures = 0
            since = response.next
            for (raw in response.events) {
                when (val event = RunEventParser.parse(raw)) {
                    is RunEvent.Delta -> streaming += event.content
                    is RunEvent.ApprovalRequested -> approvals[event.id] = event
                    is RunEvent.ApprovalResolved -> approvals.remove(event.id)
                    is RunEvent.Done -> {
                        streaming = ""
                        approvals.clear()
                        scope.launch { refresh() }
                        currentRunId = null
                    }
                    is RunEvent.Error -> {
                        error = event.message.ifBlank { "回复失败" }
                        streaming = ""
                        approvals.clear()
                        scope.launch { refresh() }
                        currentRunId = null
                    }
                    is RunEvent.Cancelled -> {
                        streaming = ""
                        approvals.clear()
                        scope.launch { refresh() }
                        currentRunId = null
                    }
                    else -> Unit
                }
            }
            if (response.finished) {
                currentRunId = null
                break
            }
            delay(1200)
            }
        }
    }

    LaunchedEffect(messages.size, streaming, approvals.size) {
        val total = messages.size + if (streaming.isNotBlank() || approvals.isNotEmpty()) 1 else 0
        if (total > 0) listState.animateScrollToItem(total - 1)
    }

    val imagePicker = rememberLauncherForActivityResult(
        ActivityResultContracts.PickMultipleVisualMedia(4)
    ) { uris ->
        pendingImages = (pendingImages + uris).take(4)
    }

    fun send() {
        if (sending) return
        if (input.isBlank() && pendingImages.isEmpty()) return
        scope.launch {
            sending = true
            try {
                val uploaded = pendingImages.map { uri ->
                    val (bytes, mime, name) = withContext(Dispatchers.IO) {
                        val resolver = context.contentResolver
                        val mime = resolver.getType(uri) ?: "image/jpeg"
                        val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                            ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
                            ?: "image"
                        val bytes = resolver.openInputStream(uri)?.use { it.readBytes() }
                            ?: error("无法读取图片")
                        Triple(bytes, mime, name)
                    }
                    require(bytes.size <= 20 * 1024 * 1024) { "图片不能超过 20MB" }
                    session.client.uploadImage(conversationId, bytes, mime, name)
                }
                val response = session.client.sendMessage(
                    conversationId = conversationId,
                    content = input.trim(),
                    attachmentIds = uploaded.map { it.id },
                )
                input = ""
                pendingImages = emptyList()
                streaming = ""
                currentRunId = response.runId
                refresh()
            } catch (exception: UnauthorizedException) {
                graph.markExpired()
                error = "连接已过期，请重新扫码"
            } catch (exception: Exception) {
                error = exception.message ?: "发送失败"
            } finally {
                sending = false
            }
        }
    }

    Column(Modifier.fillMaxSize().background(AicoBlack)) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(Icons.Outlined.ArrowBack, contentDescription = "返回", tint = AicoText)
            }
            Text("对话", color = AicoText, style = MaterialTheme.typography.titleMedium)
            if (currentRunId != null) {
                Text(" · 回复中", color = AicoMuted, style = MaterialTheme.typography.bodySmall)
            }
        }

        Box(Modifier.weight(1f)) {
            if (loading) {
                CircularProgressIndicator(
                    color = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.align(Alignment.Center),
                )
            } else {
                LazyColumn(
                    state = listState,
                    modifier = Modifier.fillMaxSize().padding(horizontal = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(messages.size) { index ->
                        MessageBubble(
                            message = messages[index],
                            session = session,
                            context = context,
                            onOpenAttachment = { list, start -> viewing = list to start },
                        )
                    }
                    if (streaming.isNotBlank()) {
                        item {
                            StreamingBubble(streaming)
                        }
                    }
                    approvals.values.forEach { approval ->
                        item(key = "approval-${approval.id}") {
                            ApprovalCard(
                                event = approval,
                                onResolve = { approved ->
                                    scope.launch {
                                        runCatching { session.client.approve(approval.id, approved) }
                                        approvals.remove(approval.id)
                                    }
                                },
                            )
                        }
                    }
                    item { Column(Modifier.padding(bottom = 8.dp)) {} }
                }
            }
        }

        if (pendingImages.isNotEmpty()) {
            Row(
                Modifier.fillMaxWidth().background(AicoCard).padding(horizontal = 12.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                pendingImages.forEach { uri ->
                    Box(Modifier.size(56.dp)) {
                        AsyncImage(
                            model = uri,
                            contentDescription = null,
                            modifier = Modifier.size(56.dp).clickable {
                                pendingImages = pendingImages - uri
                            },
                        )
                    }
                }
            }
        }

        Row(
            Modifier.fillMaxWidth().background(AicoCard).padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(
                onClick = {
                    imagePicker.launch(
                        PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)
                    )
                }
            ) {
                Icon(Icons.Outlined.AddPhotoAlternate, contentDescription = "添加图片", tint = AicoMuted)
            }
            OutlinedTextField(
                value = input,
                onValueChange = { input = it },
                placeholder = { Text("发消息给 Aico…") },
                modifier = Modifier.weight(1f),
                maxLines = 4,
            )
            IconButton(
                onClick = {
                    val runId = currentRunId
                    if (runId != null) {
                        scope.launch { runCatching { session.client.cancel(runId) } }
                    } else {
                        send()
                    }
                },
                enabled = !sending,
            ) {
                if (sending) {
                    CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
                } else {
                    Icon(
                        if (currentRunId != null) Icons.Outlined.StopCircle else Icons.Outlined.Send,
                        contentDescription = if (currentRunId != null) "停止" else "发送",
                        tint = if (currentRunId != null) AicoDanger else AicoPrimary,
                    )
                }
            }
        }
    }

    if (error != null) {
        AlertDialog(
            onDismissRequest = { error = null },
            containerColor = AicoCard,
            title = { Text("出错了", color = AicoText) },
            text = { Text(error!!, color = AicoMuted) },
            confirmButton = { TextButton(onClick = { error = null }) { Text("知道了") } },
        )
    }
    viewing?.let { (list, start) ->
        ResultViewer(
            attachments = list,
            startIndex = start,
            client = session.client,
            onDismiss = { viewing = null },
        )
    }
}

@Composable
private fun MessageBubble(
    message: Message,
    session: ActiveSession,
    context: android.content.Context,
    onOpenAttachment: (List<Attachment>, Int) -> Unit,
) {
    val attachments = message.attachments()
    if (message.content.isBlank() && attachments.isEmpty()) return
    val isUser = message.role == "user"
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = if (isUser) Arrangement.End else Arrangement.Start,
    ) {
        Column(
            Modifier
                .fillMaxWidth(0.86f)
                .background(
                    if (isUser) AicoPrimary.copy(alpha = 0.16f) else AicoCard,
                    RoundedCornerShape(16.dp),
                )
                .padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (message.content.isNotBlank()) {
                SelectionContainer {
                    Text(message.content, color = AicoText, style = MaterialTheme.typography.bodyMedium)
                }
            }
            if (attachments.isNotEmpty()) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    attachments.take(3).forEachIndexed { index, item ->
                        Box(
                            Modifier
                                .size(84.dp)
                                .background(AicoBlack, RoundedCornerShape(10.dp))
                                .clickable { onOpenAttachment(attachments, index) },
                            contentAlignment = Alignment.Center,
                        ) {
                            if (item.kind == "video") {
                                Text("视频", color = AicoMuted)
                            } else {
                                AsyncImage(
                                    model = ImageRequest.Builder(context)
                                        .data(session.client.attachmentUrl(item.id))
                                        .httpHeaders(
                                            Headers.Builder()
                                                .add("Authorization", "Bearer ${session.client.session}")
                                                .build()
                                        )
                                        .build(),
                                    contentDescription = item.name,
                                    modifier = Modifier.size(84.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
```

`StreamingBubble` 与 `ApprovalCard`：

```kotlin
@Composable
private fun StreamingBubble(text: String) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Start) {
        Column(
            Modifier
                .fillMaxWidth(0.86f)
                .background(AicoCard, RoundedCornerShape(16.dp))
                .padding(12.dp)
        ) {
            Text(text, color = AicoText)
        }
    }
}

@Composable
private fun ApprovalCard(event: RunEvent.ApprovalRequested, onResolve: (Boolean) -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .background(AicoCard, RoundedCornerShape(16.dp))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text("需要确认：${event.tool}", color = AicoWarning, style = MaterialTheme.typography.titleSmall)
        Text(event.detail, color = AicoMuted, style = MaterialTheme.typography.bodySmall)
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Button(onClick = { onResolve(true) }) { Text("同意") }
            OutlinedButton(onClick = { onResolve(false) }) { Text("拒绝") }
        }
    }
}
```

- [ ] **Step 5: 主界面加对话 tab**

`ui/MainShell.kt` 顶部导入：

```kotlin
import androidx.compose.material.icons.outlined.ChatBubbleOutline
import com.aico.mobile.ui.chat.ChatScreen
import com.aico.mobile.ui.chat.ConversationListScreen
```

底栏改为三项：

```kotlin
        bottomBar = {
            if (route in setOf("workflows", "conversations", "settings")) {
                NavigationBar {
                    NavigationBarItem(
                        selected = route == "workflows",
                        onClick = { nav.navigate("workflows") { launchSingleTop = true } },
                        icon = { Icon(Icons.Outlined.AutoAwesome, contentDescription = null) },
                        label = { Text("生成") },
                    )
                    NavigationBarItem(
                        selected = route == "conversations",
                        onClick = { nav.navigate("conversations") { launchSingleTop = true } },
                        icon = { Icon(Icons.Outlined.ChatBubbleOutline, contentDescription = null) },
                        label = { Text("对话") },
                    )
                    NavigationBarItem(
                        selected = route == "settings",
                        onClick = { nav.navigate("settings") { launchSingleTop = true } },
                        icon = { Icon(Icons.Outlined.Settings, contentDescription = null) },
                        label = { Text("设置") },
                    )
                }
            }
        }
```

`NavHost` 加：

```kotlin
            composable("conversations") {
                ConversationListScreen(
                    graph = graph,
                    onOpenChat = { id -> nav.navigate("chat/$id") },
                )
            }
            composable("chat/{id}") { entry ->
                ChatScreen(
                    graph = graph,
                    conversationId = entry.arguments?.getString("id").orEmpty(),
                    onBack = { nav.popBackStack() },
                )
            }
```

`run` 路由仍隐藏底栏（`route in setOf(...)` 已处理）。

- [ ] **Step 6: 运行测试与编译**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
./gradlew :app:testDebugUnitTest --tests "com.aico.mobile.MessageExtTest" :app:assembleDebug --stacktrace
```

Expected: PASS + BUILD SUCCESSFUL。

- [ ] **Step 7: 模拟器验证聊天**

1. 桌面 Aico 已配置对话模型。
2. 手机连接后进入「对话」→ 新建对话 → 发送「你好」。
3. 预期：显示流式回复；完成后消息落库；再发一张图，能上传并发送。
4. 触发工具审批时显示同意/拒绝卡片（可用 Agent 模式与需要审批的工具）。
5. 运行中点停止，状态变为已取消。

- [ ] **Step 8: 提交（需用户确认）**

```bash
git add app/src/main/java/com/aico/mobile/ui app/src/test
git commit -m "feat(android): add Aico chat with streaming, approvals and images"
```

### Task 8: 过期提示、release 签名与模拟器验收

**Files:**
- Modify: `app/src/main/java/com/aico/mobile/ui/MainShell.kt`（过期横幅）
- Create: `keystore.properties`（本地，不进仓库）
- Test: 端到端验收（无新增单测）

**Interfaces:**
- Consumes: `AppGraph.expired`、`AppGraph.disconnect()`。
- Produces: `app-release.apk` 自签名安装包；可复现的验收记录。

- [ ] **Step 1: 加连接过期横幅**

`MainShell.kt` 中读取：

```kotlin
    val expired by graph.expired.collectAsStateWithLifecycle()
```

把 `Scaffold` 的 content 改为：

```kotlin
    ) { padding ->
        Column(Modifier.padding(padding)) {
            if (expired) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .background(AicoWarning.copy(alpha = 0.14f))
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        "连接已过期，请重新扫码",
                        color = AicoWarning,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(onClick = { graph.disconnect() }) { Text("重新连接") }
                }
            }
            NavHost(
                navController = nav,
                startDestination = "workflows",
                modifier = Modifier.weight(1f),
            ) {
                // 现有路由保持不变
            }
        }
    }
```

补 import：

```kotlin
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.aico.mobile.ui.theme.AicoWarning
```

- [ ] **Step 2: 生成自签名 keystore**

```bash
export JAVA_HOME="D:\\Android\\jdk21"
mkdir -p /d/Android/keys
"$JAVA_HOME/bin/keytool.exe" -genkeypair -v \
  -keystore /d/Android/keys/aico-release.jks \
  -alias aico \
  -keyalg RSA -keysize 2048 -validity 10000 \
  -storepass aico-release-2026 -keypass aico-release-2026 \
  -dname "CN=Aico, OU=Aico, O=Aico, L=Shanghai, ST=Shanghai, C=CN"
```

创建 `D:\Auteur\Aico-Android\keystore.properties`：

```properties
storeFile=D:/Android/keys/aico-release.jks
storePassword=aico-release-2026
keyAlias=aico
keyPassword=aico-release-2026
```

把 `keystore.properties` 加进 `.gitignore`（不要提交密码）。

- [ ] **Step 3: 构建 release APK**

```bash
cd /d/Auteur/Aico-Android
export JAVA_HOME="D:\\Android\\jdk21"
./gradlew :app:assembleRelease --stacktrace
```

Expected: `app/build/outputs/apk/release/app-release.apk`，`BUILD SUCCESSFUL`。

验证签名与版本：

```bash
export ANDROID_HOME="D:\\Android\\sdk"
"$ANDROID_HOME/build-tools/35.0.0/apksigner.bat" verify --print-certs app/build/outputs/apk/release/app-release.apk | head -5
"$ANDROID_HOME/platform-tools/adb.exe" uninstall com.aico.mobile || true
"$ANDROID_HOME/platform-tools/adb.exe" install -r app/build/outputs/apk/release/app-release.apk
"$ANDROID_HOME/platform-tools/adb.exe" shell dumpsys package com.aico.mobile | grep -E "versionName|versionCode"
```

Expected: APK 已签名，`versionName=0.1.0`，安装成功。

- [ ] **Step 4: 完整验收清单**

在 Android 35 模拟器 + 真实 Aico 1.3.0 上逐项勾选：

- [ ] 桌面开启远程，手机手动连接 `10.0.2.2:4318` 成功，连接列表显示电脑名与「局域网」。
- [ ] 生成页显示 ComfyUI 状态与工作流分组；搜索名称/模型有效。
- [ ] 不可运行工作流置灰并显示原因。
- [ ] 文生图：运行后依次出现排队/生成/收尾阶段与耗时，完成后出图。
- [ ] 结果全屏查看、保存到相册、分享成功。
- [ ] 图生图：相册选图上传成功，工作流运行成功。
- [ ] 视频槽工作流：提示「视频素材请在桌面端运行」，不能提交。
- [ ] 视频结果可在 App 内播放并保存。
- [ ] 对话：新建会话、发送文本、流式回复、发送图片。
- [ ] 工具审批：同意/拒绝后运行继续；取消运行生效。
- [ ] 桌面撤销配对（远程访问 → 撤销）后，App 显示「连接已过期」横幅；重新连接后恢复。
- [ ] 关闭桌面远程后，生成页显示可理解的错误与重试入口。
- [ ] 公网隧道（可选）：开启 cloudflared，用公网 https 地址 + 配对码手动连接，列表与运行可用。
- [ ] 扫码：二维码解析单测通过；真机扫码由用户自测（模拟器无法可靠模拟电脑屏幕）。

- [ ] **Step 5: 记录验收结果**

把每项结果与截图保存到 `D:\Auteur\Aico-Android\.acceptance\`（本地目录，不进仓库），并在最终回复中列出未通过项。若某项失败，先修复再重新出包；不要把失败项标为完成。

---

## 完成标准

- [ ] `./gradlew :app:testDebugUnitTest` 全绿。
- [ ] `./gradlew :app:assembleDebug :app:assembleRelease` 成功，release APK 自签名可安装。
- [ ] 模拟器 + 真实 Aico 完成 Task 8 验收清单（扫码真机项除外，需用户自测）。
- [ ] 没有保存 session/配对码到日志或明文存储。
- [ ] 工作流结果保存到相册/分享可用；聊天文本、图片、审批可用。

## 规格覆盖对照

| 设计文档要求 | 实现任务 |
|---|---|
| 扫码/手动配对、多个连接、401 重扫 | Task 3、4、8 |
| 工作流列表、状态、搜索、不可运行原因 | Task 5 |
| 提示词/负面/素材槽/分辨率 | Task 6 |
| 上传参考图（≤20MB 图片） | Task 6 |
| 提交运行、排队/阶段/耗时、取消 | Task 6 |
| 结果查看、保存相册、分享、视频播放 | Task 6 |
| 对话列表、消息、流式回复、发图 | Task 7 |
| 工具审批、取消运行 | Task 7 |
| 会话过期横幅、错误态 | Task 4、5、6、7、8 |
| Aico 深色视觉、底部导航 | Task 1、5、7 |
| Keystore session、明文 HTTP 限制 | Task 3 |
| 模拟器验收、release APK | Task 8 |
| 非目标：节点编辑/图库/通知/视频素材/前台服务 | 不实现 |

