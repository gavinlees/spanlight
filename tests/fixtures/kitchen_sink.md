# Kitchen sink fixture

Prose with **bold**, *italic*, ~~strike~~, `inline code`, a [link](https://example.com),
and an image ![alt](img.png).

## Lists and quotes

- unordered item
- another *styled* item
1. ordered item
2. second

> A blockquote with **emphasis**.

## Fenced code in every curated language

```json
{ "key": "value", "n": 42, "flag": true }
```

```yaml
key: value
list:
  - a
  - b
```

```toml
[section]
key = "value"
n = 42
```

```swift
import Foundation
let greeting: String = "hello"
func add(_ a: Int, _ b: Int) -> Int { return a + b } // comment
```

```rust
fn main() {
    let s = String::from("hi"); // comment
    println!("{s}");
}
```

```python
def greet(name: str) -> str:
    # comment
    return f"hello {name}"
```

```js
const x = (a) => `template ${a}`; // comment
```

```ts
interface Point { x: number; y: number }
const p: Point = { x: 1, y: 2 };
```

```bash
#!/bin/bash
echo "hello $USER" | wc -c # comment
```

```c
int main(void) { return 0; } /* comment */
```

```cpp
auto f = [](int x) { return x * 2; }; // comment
```

```go
func main() { fmt.Println("go") } // comment
```

```html
<div class="box"><p>text</p></div>
```

```css
.box { color: #ff0000; margin: 0 auto; }
```

```sql
SELECT id, name FROM users WHERE age > 21; -- comment
```

```perl
my $greeting = "hello"; # comment
```

```dart
class Foo {
  final int count = 5;
}
```

```powershell
function Get-Greeting {
  param([string]$Name)
  Write-Host "Hello, $Name!"
}
```

```zig
pub fn main() void {
    const x: i32 = 42;
}
```

```dockerfile
FROM alpine:3.19
RUN apk add --no-cache curl
```

```graphql
query GetUser($id: ID!) {
  user(id: $id) { name }
}
```

```nginx
server {
  listen 80;
  location / { proxy_pass http://backend; }
}
```

```diff
--- a/foo.txt
+++ b/foo.txt
-old line
+new line
```

```zzz-unknown
plain raw fallback for unknown languages
```

Multibyte: 🦀 crab, 漢字 kanji, and *emphasis with 🚀 emoji*.

Final prose line without trailing newline.
