# spanlight warm-up corpus

Not a test fixture — parsed once by [warm_up()] at process start to force
syntect's lazy regex compilation for every bundled grammar off the interactive
path, instead of paying the cost mid-session on whichever document happens
to touch each language first (mde-spanlight-grammar-coldstart). Content is
real, syntactically valid snippets (borrowed from the repo-root
test_languages.md) so parsing walks into the nested contexts (strings,
comments, embeds) that a root-only smoke test would miss, not just the
top-level context of each grammar.

```python
import pygame

class Player:
    def __init__(self, screen, settings):
        self.screen = screen
        self.settings = settings
        self.image = pygame.image.load('assets/images/player.png')
        self.rect = self.image.get_rect()
        self.rect.centerx = screen.get_rect().centerx
        self.rect.bottom = screen.get_rect().bottom - 20
        self.moving_left = False

    def update(self):
        # Handle movement
        if self.moving_left and self.rect.left > 0:
            self.rect.centerx -= self.settings.player_speed
```

```javascript
class EventBus {
    #listeners = new Map();

    on(event, callback) {
        if (!this.#listeners.has(event)) {
            this.#listeners.set(event, []);
        }
        this.#listeners.get(event).push(callback);
        return () => this.off(event, callback);
    }

    emit(event, ...args) {
        const handlers = this.#listeners.get(event) ?? [];
        handlers.forEach(fn => fn(...args));
    }
}

const bus = new EventBus();
const unsubscribe = bus.on("ready", (name) => {
    console.log(`${name} is ready!`);
});
bus.emit("ready", "MDEditor");
```

```java
import java.util.List;

public interface Shape {
    double area();
}

public record Circle(double radius) implements Shape {
    @Override
    public double area() {
        return Math.PI * radius * radius;
    }
}

public class ShapeProcessor {
    public static void main(String[] args) {
        List<Shape> shapes = List.of(new Circle(2.0), new Circle(4.5));

        double totalArea = shapes.stream()
            .mapToDouble(Shape::area)
            .sum();

        try {
            System.out.printf("Total area: %.2f%n", totalArea);
        } catch (Exception e) {
            System.err.println("Failed: " + e.getMessage());
        } finally {
            System.out.println("Done.");
        }
    }
}
```

```cpp
#include <iostream>
#include <vector>
#include <memory>

class Shape {
public:
    virtual void draw() const = 0;
    virtual ~Shape() = default;
};

class Circle : public Shape {
private:
    double radius;
public:
    Circle(double r) : radius(r) {}
    
    void draw() const override {
        std::cout << "Drawing circle with radius " << radius << std::endl;
    }
};

int main() {
    std::vector<std::unique_ptr<Shape>> shapes;
    shapes.push_back(std::make_unique<Circle>(5.0));
    
    for (const auto& shape : shapes) {
        shape->draw();
    }
    return 0;
}
```

```csharp
using System;
using System.Collections.Generic;
using System.Linq;

namespace Inventory
{
    public record Item(string Name, decimal Price, int Quantity);

    public class Warehouse
    {
        private readonly List<Item> _items = new();

        public void Add(Item item) => _items.Add(item);

        public decimal TotalValue() =>
            _items.Sum(i => i.Price * i.Quantity);

        public IEnumerable<Item> LowStock(int threshold = 5) =>
            _items.Where(i => i.Quantity < threshold);
    }

    class Program
    {
        static void Main(string[] args)
        {
            var warehouse = new Warehouse();
            warehouse.Add(new Item("Widget", 3.50m, 120));
            warehouse.Add(new Item("Gadget", 12.99m, 3));

            Console.WriteLine($"Total value: {warehouse.TotalValue():C}");
            foreach (var item in warehouse.LowStock())
            {
                Console.WriteLine($"Low stock: {item.Name}");
            }
        }
    }
}
```

```typescript
interface User {
    id: number;
    username: string;
    isActive: boolean;
}

class UserManager {
    private users: Map<number, User> = new Map();

    async fetchUsers(endpoint: string): Promise<void> {
        try {
            const response = await fetch(endpoint);
            const data: User[] = await response.json();
            
            data.forEach(user => {
                this.users.set(user.id, user);
            });
            
            console.log(`Loaded ${this.users.size} users.`);
        } catch (error) {
            console.error("Failed to load users:", error);
        }
    }
}
```

```c
#include <stdio.h>
#include <stdlib.h>

typedef struct {
    char name[32];
    int age;
} Person;

Person *create_person(const char *name, int age) {
    Person *p = malloc(sizeof(Person));
    if (p == NULL) {
        return NULL;
    }
    snprintf(p->name, sizeof(p->name), "%s", name);
    p->age = age;
    return p;
}

int main(void) {
    Person *alice = create_person("Alice", 30);
    if (alice != NULL) {
        printf("%s is %d years old\n", alice->name, alice->age);
        free(alice);
    }
    return 0;
}
```

```sql
CREATE TABLE users (
    id SERIAL PRIMARY KEY,
    username VARCHAR(50) NOT NULL UNIQUE,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

INSERT INTO users (username) VALUES ('alice'), ('bob');

SELECT u.username, COUNT(o.id) AS order_count
FROM users u
LEFT JOIN orders o ON o.user_id = u.id
WHERE u.created_at > '2024-01-01'
GROUP BY u.username
HAVING COUNT(o.id) > 0
ORDER BY order_count DESC
LIMIT 10;
```

```go
package main

import (
    "errors"
    "fmt"
)

type Stack[T any] struct {
    items []T
}

func (s *Stack[T]) Push(item T) {
    s.items = append(s.items, item)
}

func (s *Stack[T]) Pop() (T, error) {
    var zero T
    if len(s.items) == 0 {
        return zero, errors.New("stack is empty")
    }
    n := len(s.items) - 1
    item := s.items[n]
    s.items = s.items[:n]
    return item, nil
}

func main() {
    stack := &Stack[int]{}
    stack.Push(1)
    stack.Push(2)

    if val, err := stack.Pop(); err == nil {
        fmt.Printf("Popped: %d\n", val)
    }
}
```

```rust
use std::collections::HashMap;

fn main() {
    let mut scores = HashMap::new();
    scores.insert(String::from("Blue"), 10);
    scores.insert(String::from("Yellow"), 50);

    for (team, score) in &scores {
        println!("{}: {}", team, score);
    }
    
    let team_name = String::from("Blue");
    let score = scores.get(&team_name).copied().unwrap_or(0);
}
```

```php
<?php

declare(strict_types=1);

interface Discountable
{
    public function discountedPrice(): float;
}

class Product implements Discountable
{
    public function __construct(
        private string $name,
        private float $price,
        private float $discount = 0.0
    ) {}

    public function discountedPrice(): float
    {
        return $this->price * (1 - $this->discount);
    }
}

$products = [
    new Product("Keyboard", 89.99, 0.1),
    new Product("Mouse", 29.99),
];

foreach ($products as $product) {
    printf("Price: $%.2f\n", $product->discountedPrice());
}
```

```kotlin
data class User(val name: String, val age: Int)

sealed class Result<out T> {
    data class Success<T>(val value: T) : Result<T>()
    data class Failure(val error: String) : Result<Nothing>()
}

fun findUser(id: Int): Result<User> {
    return if (id == 1) {
        Result.Success(User("Alice", 30))
    } else {
        Result.Failure("User not found")
    }
}

fun main() {
    val users = listOf(User("Alice", 30), User("Bob", 25))
    val adults = users.filter { it.age >= 18 }.map { it.name }

    when (val result = findUser(1)) {
        is Result.Success -> println("Found: ${result.value.name}")
        is Result.Failure -> println("Error: ${result.error}")
    }

    println("Adults: $adults")
}
```

```swift
import Foundation
import SwiftUI

class NetworkManager: ObservableObject {
    @Published var data: [String] = []
    
    func fetchData(from url: URL) async throws {
        let (responseData, response) = try await URLSession.shared.data(from: url)
        
        guard let httpResponse = response as? HTTPURLResponse, 
              httpResponse.statusCode == 200 else {
            throw URLError(.badServerResponse)
        }
        
        let decoder = JSONDecoder()
        self.data = try decoder.decode([String].self, from: responseData)
        print("Data loaded successfully!")
    }
}
```

```ruby
module Greetable
  def greet
    "Hello, #{name}!"
  end
end

class Person
  include Greetable
  attr_accessor :name, :age

  def initialize(name, age)
    @name = name
    @age = age
  end

  def adult?
    age >= 18
  end
end

people = [Person.new("Alice", 30), Person.new("Bob", 15)]
adults = people.select(&:adult?)

adults.each do |person|
  puts person.greet
end

puts "Total adults: #{adults.length}"
```

```dart
abstract class Animal {
  String get name;
  String makeSound();
}

class Dog implements Animal {
  @override
  final String name;

  Dog(this.name);

  @override
  String makeSound() => "Woof!";
}

void main() {
  final animals = <Animal>[Dog("Rex"), Dog("Fido")];

  for (final animal in animals) {
    print("${animal.name} says ${animal.makeSound()}");
  }

  final loudNames = animals
      .map((a) => a.name.toUpperCase())
      .where((name) => name.length > 3)
      .toList();

  print("Loud names: $loudNames");
}
```

```r
library(dplyr)

process_scores <- function(data, threshold = 50) {
  data %>%
    filter(score >= threshold) %>%
    mutate(grade = ifelse(score >= 90, "A", "B")) %>%
    arrange(desc(score))
}

scores <- data.frame(
  name = c("Alice", "Bob", "Carol"),
  score = c(95, 42, 78)
)

result <- process_scores(scores)
print(result)

cat(sprintf("Top scorer: %s\n", result$name[1]))
```

```matlab
function result = fibonacci(n)
    if n <= 1
        result = n;
        return;
    end

    a = 0;
    b = 1;
    for i = 2:n
        temp = a + b;
        a = b;
        b = temp;
    end
    result = b;
end

values = arrayfun(@fibonacci, 0:10);
disp('Fibonacci sequence:');
disp(values);

total = sum(values);
fprintf('Sum: %d\n', total);
```

```bash
#!/bin/bash

echo "Starting build process..."

if [ -d "./build" ]; then
    echo "Cleaning old build..."
    rm -rf ./build/*
else
    mkdir ./build
fi

for file in src/*.c; do
    echo "Compiling $file"
    gcc -c "$file" -o "build/$(basename "$file" .c).o"
done

echo "Build complete!"
```

```powershell
function Get-DiskSummary {
    param(
        [string]$Path = "C:\"
    )

    $items = Get-ChildItem -Path $Path -Recurse -ErrorAction SilentlyContinue
    $totalSize = ($items | Measure-Object -Property Length -Sum).Sum

    [PSCustomObject]@{
        Path        = $Path
        FileCount   = $items.Count
        TotalSizeMB = [math]::Round($totalSize / 1MB, 2)
    }
}

$summary = Get-DiskSummary -Path "."
Write-Host "Files: $($summary.FileCount)"
Write-Host "Size: $($summary.TotalSizeMB) MB"

if ($summary.TotalSizeMB -gt 1000) {
    Write-Warning "Directory is larger than 1GB"
}
```

```zig
const std = @import("std");

const Point = struct {
    x: f64,
    y: f64,

    fn distance(self: Point, other: Point) f64 {
        const dx = self.x - other.x;
        const dy = self.y - other.y;
        return std.math.sqrt(dx * dx + dy * dy);
    }
};

pub fn main() !void {
    const p1 = Point{ .x = 0.0, .y = 0.0 };
    const p2 = Point{ .x = 3.0, .y = 4.0 };

    const dist = p1.distance(p2);
    std.debug.print("Distance: {d}\n", .{dist});

    var i: u32 = 0;
    while (i < 5) : (i += 1) {
        std.debug.print("Count: {}\n", .{i});
    }
}
```

```julia
struct Point
    x::Float64
    y::Float64
end

distance(a::Point, b::Point) = sqrt((a.x - b.x)^2 + (a.y - b.y)^2)

function closest_pair(points::Vector{Point})
    best = Inf
    pair = (points[1], points[2])
    for i in 1:length(points)
        for j in (i+1):length(points)
            d = distance(points[i], points[j])
            if d < best
                best = d
                pair = (points[i], points[j])
            end
        end
    end
    return pair, best
end

pts = [Point(0, 0), Point(3, 4), Point(1, 1)]
pair, dist = closest_pair(pts)
println("Closest pair distance: $dist")
```

```scala
sealed trait Shape
case class Circle(radius: Double) extends Shape
case class Rectangle(width: Double, height: Double) extends Shape

object Shape {
  def area(shape: Shape): Double = shape match {
    case Circle(r)       => math.Pi * r * r
    case Rectangle(w, h) => w * h
  }
}

object Main extends App {
  val shapes: List[Shape] = List(Circle(2.0), Rectangle(3.0, 4.0))

  val totalArea = shapes.map(Shape.area).sum
  println(s"Total area: $totalArea")

  shapes.foreach {
    case Circle(r)       => println(s"Circle with radius $r")
    case Rectangle(w, h) => println(s"Rectangle ${w}x${h}")
  }
}
```

```elixir
defmodule Calculator do
  def area(:circle, radius), do: :math.pi() * radius * radius
  def area(:rectangle, width, height), do: width * height

  def describe(shapes) do
    Enum.map(shapes, fn
      {:circle, r} -> "Circle area: #{area(:circle, r)}"
      {:rectangle, w, h} -> "Rectangle area: #{area(:rectangle, w, h)}"
    end)
  end
end

shapes = [{:circle, 2.0}, {:rectangle, 3.0, 4.0}]

shapes
|> Calculator.describe()
|> Enum.each(&IO.puts/1)

total =
  Enum.reduce(shapes, 0, fn
    {:circle, r}, acc -> acc + Calculator.area(:circle, r)
    {:rectangle, w, h}, acc -> acc + Calculator.area(:rectangle, w, h)
  end)

IO.puts("Total: #{total}")
```

```haskell
module Main where

data Shape = Circle Double | Rectangle Double Double

area :: Shape -> Double
area (Circle r) = pi * r * r
area (Rectangle w h) = w * h

describe :: Shape -> String
describe shape = "Area: " ++ show (area shape)

main :: IO ()
main = do
  let shapes = [Circle 2.0, Rectangle 3.0 4.0]
  mapM_ (putStrLn . describe) shapes

  let total = sum (map area shapes)
  putStrLn $ "Total area: " ++ show total
```

```lua
local Animal = {}
Animal.__index = Animal

function Animal.new(name, sound)
    local self = setmetatable({}, Animal)
    self.name = name
    self.sound = sound
    return self
end

function Animal:speak()
    return string.format("%s says %s", self.name, self.sound)
end

local animals = {
    Animal.new("Dog", "Woof"),
    Animal.new("Cat", "Meow"),
}

for i, animal in ipairs(animals) do
    print(i, animal:speak())
end

local count = #animals
print("Total animals: " .. count)
```

```groovy
class Task {
    String title
    boolean done = false

    String describe() {
        "${done ? '[x]' : '[ ]'} ${title}"
    }
}

def tasks = [
    new Task(title: "Write tests"),
    new Task(title: "Review PR", done: true),
]

tasks.each { task ->
    println task.describe()
}

def pending = tasks.findAll { !it.done }
println "Pending: ${pending.size()}"

def closure = { int x, int y -> x + y }
println "Sum: ${closure(2, 3)}"
```

```objectpascal
program ShapeDemo;

type
  TShape = class
  public
    function Area: Double; virtual; abstract;
  end;

  TCircle = class(TShape)
  private
    FRadius: Double;
  public
    constructor Create(Radius: Double);
    function Area: Double; override;
  end;

constructor TCircle.Create(Radius: Double);
begin
  FRadius := Radius;
end;

function TCircle.Area: Double;
begin
  Result := Pi * FRadius * FRadius;
end;

var
  Shape: TShape;
begin
  Shape := TCircle.Create(2.0);
  try
    WriteLn('Area: ', Shape.Area: 0: 2);
  finally
    Shape.Free;
  end;
end.
```

```perl
use strict;
use warnings;

my %inventory = (
    widgets => 42,
    gadgets => 7,
);

sub total_value {
    my (%items) = @_;
    my $total = 0;
    $total += $_ for values %items;
    return $total;
}

for my $item (sort keys %inventory) {
    printf "%-10s %d\n", $item, $inventory{$item};
}

my $total = total_value(%inventory);
print "Total items: $total\n" if $total > 0;
```

```objectivec
#import <Foundation/Foundation.h>

@interface Person : NSObject
@property (nonatomic, strong) NSString *name;
@property (nonatomic, assign) NSInteger age;
- (instancetype)initWithName:(NSString *)name age:(NSInteger)age;
- (BOOL)isAdult;
@end

@implementation Person

- (instancetype)initWithName:(NSString *)name age:(NSInteger)age {
    self = [super init];
    if (self) {
        _name = name;
        _age = age;
    }
    return self;
}

- (BOOL)isAdult {
    return self.age >= 18;
}

@end

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        Person *alice = [[Person alloc] initWithName:@"Alice" age:30];
        NSLog(@"%@ is adult: %@", alice.name, [alice isAdult] ? @"YES" : @"NO");
    }
    return 0;
}
```

```cobol
IDENTIFICATION DIVISION.
PROGRAM-ID. INVENTORY-REPORT.

DATA DIVISION.
WORKING-STORAGE SECTION.
01 WS-ITEM-COUNT        PIC 9(4) VALUE 0.
01 WS-TOTAL-VALUE       PIC 9(6)V99 VALUE 0.
01 WS-ITEM-PRICE        PIC 9(4)V99 VALUE 19.99.
01 WS-ITEM-QTY          PIC 9(3) VALUE 25.

PROCEDURE DIVISION.
MAIN-LOGIC.
    COMPUTE WS-TOTAL-VALUE = WS-ITEM-PRICE * WS-ITEM-QTY
    MOVE WS-ITEM-QTY TO WS-ITEM-COUNT
    DISPLAY "Item count: " WS-ITEM-COUNT
    DISPLAY "Total value: " WS-TOTAL-VALUE

    IF WS-TOTAL-VALUE > 100
        DISPLAY "High value order"
    ELSE
        DISPLAY "Standard order"
    END-IF

    STOP RUN.
```

```json
{
  "project": "MDEditor",
  "version": "1.0.0",
  "dependencies": {
    "prismjs": "^1.29.0",
    "pulldown-cmark": "0.9.3"
  },
  "settings": {
    "darkMode": true,
    "zoomLevel": 1.5,
    "features": ["syntax-highlighting", "math", "mermaid"]
  }
}
```

```dockerfile
FROM rust:1.82-slim AS builder
WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
COPY --from=builder /app/target/release/mdeditor_core /usr/local/bin/
ENTRYPOINT ["mdeditor_core"]
```

```toml
[package]
name = "mdeditor_core"
version = "0.1.0"
edition = "2021"

[dependencies]
uniffi = { version = "0.28", features = ["cli"] }
thiserror = "1.0"

[features]
default = ["ghost-publishing"]
```

```graphql
query GetDocument($id: ID!) {
  document(id: $id) {
    title
    body
    author {
      name
    }
  }
}
```

```nginx
server {
    listen 443 ssl;
    server_name mdeditor.example.com;

    location /api/ {
        proxy_pass http://localhost:8080;
        proxy_set_header Host $host;
    }
}
```

```diff
--- a/src/spanlight/assets/syntaxes/Markdown.sublime-syntax
+++ b/src/spanlight/assets/syntaxes/Markdown.sublime-syntax
@@ -1449,7 +1449,7 @@
     - match: |-
          (?x)
           {{fenced_code_block_start}}
-          ((?i:golang))
+          ((?i:go|golang))
           {{fenced_code_block_trailing_infostring_characters}}
```

```css
:root {
    --accent: #7c3aed;
}

.card {
    display: flex;
    flex-direction: column;
    padding: 1rem 1.5rem;
    border-radius: 8px;
    background: linear-gradient(135deg, var(--accent), #4338ca);
}

.card:hover::after {
    content: "";
    opacity: 0.8;
}

@media (max-width: 600px) {
    .card { padding: 0.5rem; }
}
```

```html
<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Example</title>
    <style>body { margin: 0; }</style>
</head>
<body>
    <!-- main content -->
    <div class="card" data-id="42">
        <p>Hello, <strong>world</strong>!</p>
    </div>
    <script>
        console.log("loaded");
    </script>
</body>
</html>
```

```yaml
project: MDEditor
version: 1.0.0
features:
  - syntax-highlighting
  - math
  - mermaid
settings:
  darkMode: true
  zoomLevel: 1.5
authors:
  - name: Alice
    role: maintainer
  - name: Bob
    role: contributor
notes: |
  Multi-line block
  scalar value.
```

```objective-c++
#import <Foundation/Foundation.h>
#include <vector>
#include <string>

class Inventory {
public:
    void add(const std::string &name, int qty) {
        items_.push_back(std::make_pair(name, qty));
    }

    int total() const {
        int sum = 0;
        for (const auto &item : items_) {
            sum += item.second;
        }
        return sum;
    }

private:
    std::vector<std::pair<std::string, int>> items_;
};

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        Inventory inv;
        inv.add("widgets", 5);
        NSLog(@"Total: %d", inv.total());
    }
    return 0;
}
```
