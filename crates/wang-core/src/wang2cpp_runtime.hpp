// Wang2C++ runtime. Embedded into every generated translation unit so the
// emitted executable has no dependency on the Wang toolchain.
#pragma once
#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <functional>
#include <initializer_list>
#include <iostream>
#include <map>
#include <memory>
#include <random>
#include <sstream>
#include <stdexcept>
#include <string>
#include <thread>
#include <utility>
#include <vector>

namespace wang {

struct WValue {
    enum class Kind { Nil, Bool, Int, Float, Str, Array, Object };
    Kind kind = Kind::Nil;
    bool b = false;
    long long i = 0;
    double f = 0.0;
    std::string s;
    std::shared_ptr<std::vector<WValue>> arr;
    std::shared_ptr<std::map<std::string, WValue>> obj;
    std::string cls;

    static WValue nil() { return WValue{}; }
    static WValue boolean(bool v) {
        WValue x;
        x.kind = Kind::Bool;
        x.b = v;
        return x;
    }
    static WValue integer(long long v) {
        WValue x;
        x.kind = Kind::Int;
        x.i = v;
        return x;
    }
    static WValue floating(double v) {
        WValue x;
        x.kind = Kind::Float;
        x.f = v;
        return x;
    }
    static WValue str(std::string v) {
        WValue x;
        x.kind = Kind::Str;
        x.s = std::move(v);
        return x;
    }
    static WValue array() {
        WValue x;
        x.kind = Kind::Array;
        x.arr = std::make_shared<std::vector<WValue>>();
        x.cls = "List";
        return x;
    }
    static WValue object(std::string cls_name) {
        WValue x;
        x.kind = Kind::Object;
        x.obj = std::make_shared<std::map<std::string, WValue>>();
        x.cls = std::move(cls_name);
        return x;
    }
    bool is_nil() const { return kind == Kind::Nil; }
    bool is_number() const { return kind == Kind::Int || kind == Kind::Float; }
    double number() const { return kind == Kind::Int ? static_cast<double>(i) : f; }
};

inline std::string w_float_text(double v) {
    std::ostringstream out;
    out.precision(15);
    out << v;
    std::string text = out.str();
    if (text.find('.') != std::string::npos) {
        while (!text.empty() && text.back() == '0') text.pop_back();
        if (!text.empty() && text.back() == '.') text.pop_back();
    }
    return text;
}

inline std::string w_display(const WValue& v);

inline std::string w_display(const WValue& v) {
    switch (v.kind) {
        case WValue::Kind::Nil:
            return "";
        case WValue::Kind::Bool:
            return v.b ? "true" : "false";
        case WValue::Kind::Int:
            return std::to_string(v.i);
        case WValue::Kind::Float:
            return w_float_text(v.f);
        case WValue::Kind::Str:
            return v.s;
        case WValue::Kind::Array: {
            std::string out = "[";
            for (size_t n = 0; n < v.arr->size(); ++n) {
                if (n) out += ", ";
                out += w_display((*v.arr)[n]);
            }
            return out + "]";
        }
        case WValue::Kind::Object: {
            if (v.cls == "Map") {
                std::string out = "{";
                bool first = true;
                for (const auto& [key, value] : *v.obj) {
                    if (!first) out += ", ";
                    first = false;
                    out += key + ": " + w_display(value);
                }
                return out + "}";
            }
            std::string out = v.cls + " { ";
            bool first = true;
            for (const auto& [key, value] : *v.obj) {
                if (!first) out += ", ";
                first = false;
                out += key + ": " + w_display(value);
            }
            return out + " }";
        }
    }
    return "";
}

inline std::string w_type_name(const WValue& v) {
    switch (v.kind) {
        case WValue::Kind::Nil: return "void";
        case WValue::Kind::Bool: return "bool";
        case WValue::Kind::Int: return "i64";
        case WValue::Kind::Float: return "f64";
        case WValue::Kind::Str: return "string";
        case WValue::Kind::Array: return v.cls;
        case WValue::Kind::Object: return v.cls;
    }
    return "void";
}

inline WValue w_default(const std::string& ty) {
    if (ty == "bool") return WValue::boolean(false);
    if (ty == "string") return WValue::str("");
    if (ty == "f32" || ty == "f64") return WValue::floating(0.0);
    if (ty.rfind("i8", 0) == 0 || ty.rfind("i16", 0) == 0 || ty.rfind("i32", 0) == 0 ||
        ty.rfind("i64", 0) == 0 || ty.rfind("u8", 0) == 0 || ty.rfind("u16", 0) == 0 ||
        ty.rfind("u32", 0) == 0 || ty.rfind("u64", 0) == 0) {
        return WValue::integer(0);
    }
    return WValue::nil();
}

inline bool w_truth(const WValue& v) {
    if (v.kind == WValue::Kind::Bool) return v.b;
    throw std::runtime_error("expected `bool`, found `" + w_type_name(v) + "`");
}

inline bool w_equal(const WValue& a, const WValue& b) {
    if (a.is_number() && b.is_number()) return a.number() == b.number();
    if (a.kind != b.kind) return false;
    switch (a.kind) {
        case WValue::Kind::Nil: return true;
        case WValue::Kind::Bool: return a.b == b.b;
        case WValue::Kind::Int: return a.i == b.i;
        case WValue::Kind::Float: return a.f == b.f;
        case WValue::Kind::Str: return a.s == b.s;
        case WValue::Kind::Array: return a.arr == b.arr;
        case WValue::Kind::Object: return a.obj == b.obj;
    }
    return false;
}

inline WValue w_bin(char op, const WValue& a, const WValue& b) {
    if (op == '+' && (a.kind == WValue::Kind::Str || b.kind == WValue::Kind::Str)) {
        return WValue::str(w_display(a) + w_display(b));
    }
    if (a.is_number() && b.is_number()) {
        bool use_float = a.kind == WValue::Kind::Float || b.kind == WValue::Kind::Float;
        double x = a.number();
        double y = b.number();
        switch (op) {
            case '+': return use_float ? WValue::floating(x + y) : WValue::integer(a.i + b.i);
            case '-': return use_float ? WValue::floating(x - y) : WValue::integer(a.i - b.i);
            case '*': return use_float ? WValue::floating(x * y) : WValue::integer(a.i * b.i);
            case '/':
                if (y == 0) throw std::runtime_error("division by zero");
                return use_float ? WValue::floating(x / y) : WValue::integer(a.i / b.i);
            case '%':
                if (y == 0) throw std::runtime_error("division by zero");
                return use_float ? WValue::floating(std::fmod(x, y)) : WValue::integer(a.i % b.i);
            case '<': return WValue::boolean(x < y);
            case 'l': return WValue::boolean(x <= y);
            case '>': return WValue::boolean(x > y);
            case 'g': return WValue::boolean(x >= y);
            case '=': return WValue::boolean(x == y);
            case '!': return WValue::boolean(x != y);
        }
    }
    if (a.kind == WValue::Kind::Str && b.kind == WValue::Kind::Str) {
        if (op == '=') return WValue::boolean(a.s == b.s);
        if (op == '!') return WValue::boolean(a.s != b.s);
        if (op == '<') return WValue::boolean(a.s < b.s);
        if (op == 'l') return WValue::boolean(a.s <= b.s);
        if (op == '>') return WValue::boolean(a.s > b.s);
        if (op == 'g') return WValue::boolean(a.s >= b.s);
    }
    if (op == '=') return WValue::boolean(w_equal(a, b));
    if (op == '!') return WValue::boolean(!w_equal(a, b));
    throw std::runtime_error("invalid operands for operator");
}

inline WValue w_neg(const WValue& v) {
    if (v.kind == WValue::Kind::Int) return WValue::integer(-v.i);
    if (v.kind == WValue::Kind::Float) return WValue::floating(-v.f);
    throw std::runtime_error("unary `-` requires a number");
}

inline WValue w_not(const WValue& v) { return WValue::boolean(!w_truth(v)); }

inline WValue w_array(std::initializer_list<WValue> items) {
    WValue out = WValue::array();
    for (const auto& item : items) out.arr->push_back(item);
    return out;
}

inline WValue w_concat(std::initializer_list<WValue> items) {
    std::string out;
    for (const auto& item : items) out += w_display(item);
    return WValue::str(out);
}

inline WValue w_to_string(const WValue& v) { return WValue::str(w_display(v)); }

inline WValue w_object(const std::string& name) { return WValue::object(name); }

inline WValue& w_obj_slot(WValue& object, const std::string& name) {
    if (object.kind != WValue::Kind::Object) {
        throw std::runtime_error("value is not an object");
    }
    return (*object.obj)[name];
}

inline WValue w_field(const WValue& object, const std::string& name) {
    if (object.kind != WValue::Kind::Object) {
        throw std::runtime_error("cannot read field `" + name + "` from `" + w_type_name(object) + "`");
    }
    auto it = object.obj->find(name);
    if (it == object.obj->end()) throw std::runtime_error("object has no field `" + name + "`");
    return it->second;
}

inline void w_field_set(WValue& object, const std::string& name, WValue value) {
    if (object.kind != WValue::Kind::Object) {
        throw std::runtime_error("cannot assign a field of `" + w_type_name(object) + "`");
    }
    (*object.obj)[name] = std::move(value);
}

inline long long w_as_int(const WValue& v) {
    if (v.kind == WValue::Kind::Int) return v.i;
    if (v.kind == WValue::Kind::Float) return static_cast<long long>(v.f);
    if (v.kind == WValue::Kind::Bool) return v.b ? 1 : 0;
    if (v.kind == WValue::Kind::Str) {
        try { return std::stoll(v.s); } catch (...) { return 0; }
    }
    return 0;
}

inline double w_as_double(const WValue& v) {
    if (v.kind == WValue::Kind::Float) return v.f;
    if (v.kind == WValue::Kind::Int) return static_cast<double>(v.i);
    if (v.kind == WValue::Kind::Bool) return v.b ? 1.0 : 0.0;
    if (v.kind == WValue::Kind::Str) {
        try { return std::stod(v.s); } catch (...) { return 0.0; }
    }
    return 0.0;
}

inline WValue w_index(const WValue& base, const WValue& index) {
    long long at = w_as_int(index);
    if (base.kind == WValue::Kind::Array) {
        if (at < 0 || static_cast<size_t>(at) >= base.arr->size()) {
            throw std::runtime_error("array index out of bounds");
        }
        return (*base.arr)[static_cast<size_t>(at)];
    }
    if (base.kind == WValue::Kind::Str) {
        if (at < 0 || static_cast<size_t>(at) >= base.s.size()) {
            throw std::runtime_error("string index out of bounds");
        }
        return WValue::str(base.s.substr(static_cast<size_t>(at), 1));
    }
    throw std::runtime_error("cannot index `" + w_type_name(base) + "`");
}

inline void w_index_set(const WValue& base, const WValue& index, WValue value) {
    long long at = w_as_int(index);
    if (base.kind != WValue::Kind::Array) {
        throw std::runtime_error("cannot index-assign `" + w_type_name(base) + "`");
    }
    if (at < 0 || static_cast<size_t>(at) >= base.arr->size()) {
        throw std::runtime_error("array index out of bounds");
    }
    (*base.arr)[static_cast<size_t>(at)] = std::move(value);
}

inline WValue w_cast(const WValue& v, const std::string& ty) {
    if (ty == "bool") {
        if (v.kind == WValue::Kind::Bool) return v;
        if (v.is_number()) return WValue::boolean(v.number() != 0);
        if (v.kind == WValue::Kind::Str) return WValue::boolean(v.s == "true");
        return WValue::boolean(false);
    }
    if (ty == "f32" || ty == "f64") return WValue::floating(w_as_double(v));
    if (ty == "string") return WValue::str(w_display(v));
    if (ty.rfind("i", 0) == 0 && ty.size() > 1) {
        long long n = w_as_int(v);
        if (ty == "i8") n = static_cast<int8_t>(n);
        else if (ty == "i16") n = static_cast<int16_t>(n);
        else if (ty == "i32") n = static_cast<int32_t>(n);
        return WValue::integer(n);
    }
    if (ty.rfind("u", 0) == 0 && ty.size() > 1) {
        unsigned long long n = static_cast<unsigned long long>(w_as_int(v));
        if (ty == "u8") n = static_cast<uint8_t>(n);
        else if (ty == "u16") n = static_cast<uint16_t>(n);
        else if (ty == "u32") n = static_cast<uint32_t>(n);
        return WValue::integer(static_cast<long long>(n));
    }
    return v;
}

inline WValue w_method(const WValue& recv, const std::string& name, std::vector<WValue> args) {
    if (recv.kind == WValue::Kind::Array) {
        if (recv.cls == "Set") {
            if (name == "len") return WValue::integer(static_cast<long long>(recv.arr->size()));
            if (name == "add") {
                WValue value = args.empty() ? WValue::nil() : args[0];
                for (const auto& item : *recv.arr) if (w_equal(item, value)) return WValue::boolean(false);
                recv.arr->push_back(value);
                return WValue::boolean(true);
            }
            if (name == "has") {
                for (const auto& item : *recv.arr) if (w_equal(item, args[0])) return WValue::boolean(true);
                return WValue::boolean(false);
            }
            if (name == "remove") {
                for (auto it = recv.arr->begin(); it != recv.arr->end(); ++it) {
                    if (w_equal(*it, args[0])) { recv.arr->erase(it); return WValue::boolean(true); }
                }
                return WValue::boolean(false);
            }
            if (name == "clear") { recv.arr->clear(); return WValue::nil(); }
            if (name == "values") return recv;
        }
        if (recv.cls == "Queue") {
            if (name == "len") return WValue::integer(static_cast<long long>(recv.arr->size()));
            if (name == "push" || name == "enqueue") {
                recv.arr->push_back(args.empty() ? WValue::nil() : args[0]);
                return WValue::nil();
            }
            if (name == "pop" || name == "dequeue") {
                if (recv.arr->empty()) throw std::runtime_error("pop from empty queue");
                WValue out = recv.arr->front();
                recv.arr->erase(recv.arr->begin());
                return out;
            }
            if (name == "peek") {
                if (recv.arr->empty()) throw std::runtime_error("peek from empty queue");
                return recv.arr->front();
            }
            if (name == "clear") { recv.arr->clear(); return WValue::nil(); }
        }
        if (name == "len") return WValue::integer(static_cast<long long>(recv.arr->size()));
        if (name == "push" || name == "enqueue") {
            recv.arr->push_back(args.empty() ? WValue::nil() : args[0]);
            return WValue::nil();
        }
        if (name == "pop" || name == "dequeue") {
            if (recv.arr->empty()) throw std::runtime_error("pop from empty list");
            WValue out = recv.arr->back();
            recv.arr->pop_back();
            return out;
        }
        if (name == "peek") {
            if (recv.arr->empty()) throw std::runtime_error("peek from empty queue");
            return recv.arr->front();
        }
        if (name == "insert") {
            long long at = w_as_int(args[0]);
            at = std::clamp<long long>(at, 0, static_cast<long long>(recv.arr->size()));
            recv.arr->insert(recv.arr->begin() + at, args[1]);
            return WValue::nil();
        }
        if (name == "remove") {
            long long at = w_as_int(args[0]);
            if (at < 0 || static_cast<size_t>(at) >= recv.arr->size()) {
                throw std::runtime_error("remove index out of bounds");
            }
            WValue out = (*recv.arr)[static_cast<size_t>(at)];
            recv.arr->erase(recv.arr->begin() + at);
            return out;
        }
        if (name == "clear") { recv.arr->clear(); return WValue::nil(); }
        if (name == "contains") {
            for (const auto& item : *recv.arr) if (w_equal(item, args[0])) return WValue::boolean(true);
            return WValue::boolean(false);
        }
        if (name == "join") {
            std::string out;
            std::string sep = args.empty() ? "" : w_display(args[0]);
            for (size_t n = 0; n < recv.arr->size(); ++n) {
                if (n) out += sep;
                out += w_display((*recv.arr)[n]);
            }
            return WValue::str(out);
        }
    }
    if (recv.kind == WValue::Kind::Object && recv.cls == "Map") {
        auto& map = *recv.obj;
        if (name == "len") return WValue::integer(static_cast<long long>(map.size()));
        if (name == "set" || name == "put") {
            map[w_display(args[0])] = args[1];
            return WValue::nil();
        }
        if (name == "get" || name == "get_or") {
            auto it = map.find(w_display(args[0]));
            if (it != map.end()) return it->second;
            if (name == "get_or") return args[1];
            throw std::runtime_error("map has no key `" + w_display(args[0]) + "`");
        }
        if (name == "has") return WValue::boolean(map.count(w_display(args[0])) != 0);
        if (name == "remove") {
            auto it = map.find(w_display(args[0]));
            if (it == map.end()) throw std::runtime_error("map has no key");
            WValue out = it->second;
            map.erase(it);
            return out;
        }
        if (name == "clear") { map.clear(); return WValue::nil(); }
        if (name == "keys" || name == "values") {
            WValue out = WValue::array();
            for (const auto& [key, value] : map) {
                out.arr->push_back(name == "keys" ? WValue::str(key) : value);
            }
            return out;
        }
    }
    if (recv.kind == WValue::Kind::Str) {
        const std::string& s = recv.s;
        if (name == "len") return WValue::integer(static_cast<long long>(s.size()));
        if (name == "contains") return WValue::boolean(s.find(w_display(args[0])) != std::string::npos);
        if (name == "starts_with") return WValue::boolean(s.rfind(w_display(args[0]), 0) == 0);
        if (name == "ends_with") {
            std::string suffix = w_display(args[0]);
            return WValue::boolean(s.size() >= suffix.size() &&
                s.compare(s.size() - suffix.size(), suffix.size(), suffix) == 0);
        }
        if (name == "substr") {
            long long start = w_as_int(args[0]);
            long long len = w_as_int(args[1]);
            if (start < 0) start = 0;
            if (len < 0) len = 0;
            return WValue::str(s.substr(static_cast<size_t>(start), static_cast<size_t>(len)));
        }
        if (name == "split") {
            std::string sep = w_display(args[0]);
            WValue out = WValue::array();
            if (sep.empty()) {
                for (char c : s) out.arr->push_back(WValue::str(std::string(1, c)));
                return out;
            }
            size_t at = 0;
            while (true) {
                size_t next = s.find(sep, at);
                if (next == std::string::npos) {
                    out.arr->push_back(WValue::str(s.substr(at)));
                    break;
                }
                out.arr->push_back(WValue::str(s.substr(at, next - at)));
                at = next + sep.size();
            }
            return out;
        }
        if (name == "trim") {
            size_t begin = s.find_first_not_of(" \t\r\n");
            size_t end = s.find_last_not_of(" \t\r\n");
            if (begin == std::string::npos) return WValue::str("");
            return WValue::str(s.substr(begin, end - begin + 1));
        }
        if (name == "to_upper") {
            std::string out = s;
            std::transform(out.begin(), out.end(), out.begin(), [](unsigned char c) { return std::toupper(c); });
            return WValue::str(out);
        }
        if (name == "to_lower") {
            std::string out = s;
            std::transform(out.begin(), out.end(), out.begin(), [](unsigned char c) { return std::tolower(c); });
            return WValue::str(out);
        }
        if (name == "to_int" || name == "to_i64") return WValue::integer(w_as_int(recv));
        if (name == "to_f64") return WValue::floating(w_as_double(recv));
        if (name == "replace") {
            std::string from = w_display(args[0]);
            std::string to = w_display(args[1]);
            std::string out = s;
            if (!from.empty()) {
                size_t at = 0;
                while ((at = out.find(from, at)) != std::string::npos) {
                    out.replace(at, from.size(), to);
                    at += to.size();
                }
            }
            return WValue::str(out);
        }
        if (name == "index_of") {
            size_t at = s.find(w_display(args[0]));
            return WValue::integer(at == std::string::npos ? -1 : static_cast<long long>(at));
        }
    }
    throw std::runtime_error("type `" + w_type_name(recv) + "` has no method `" + name + "`");
}

inline void w_print_text(const std::string& text) { std::cout << text; std::cout.flush(); }
inline void w_eprint_text(const std::string& text) { std::cerr << text; std::cerr.flush(); }

inline WValue w_args_array();

inline std::string w_json_escape(const std::string& text) {
    std::string out;
    for (char c : text) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default: out += c;
        }
    }
    return out;
}

inline std::string w_json_write(const WValue& v, int indent, int depth) {
    auto pad = [&](int n) { return std::string(static_cast<size_t>(n), ' '); };
    switch (v.kind) {
        case WValue::Kind::Nil: return "null";
        case WValue::Kind::Bool: return v.b ? "true" : "false";
        case WValue::Kind::Int: return std::to_string(v.i);
        case WValue::Kind::Float: return w_float_text(v.f);
        case WValue::Kind::Str: return "\"" + w_json_escape(v.s) + "\"";
        case WValue::Kind::Array: {
            std::string out = "[";
            for (size_t n = 0; n < v.arr->size(); ++n) {
                if (n) out += ",";
                if (indent > 0) out += "\n" + pad(indent * (depth + 1));
                out += w_json_write((*v.arr)[n], indent, depth + 1);
            }
            if (indent > 0 && !v.arr->empty()) out += "\n" + pad(indent * depth);
            return out + "]";
        }
        case WValue::Kind::Object: {
            std::string out = "{";
            bool first = true;
            for (const auto& [key, value] : *v.obj) {
                if (!first) out += ",";
                first = false;
                if (indent > 0) out += "\n" + pad(indent * (depth + 1));
                out += "\"" + w_json_escape(key) + "\":" + (indent > 0 ? " " : "") +
                       w_json_write(value, indent, depth + 1);
            }
            if (indent > 0 && !v.obj->empty()) out += "\n" + pad(indent * depth);
            return out + "}";
        }
    }
    return "null";
}

class WJsonParser {
  public:
    explicit WJsonParser(const std::string& text) : text_(text) {}
    WValue parse() {
        skip();
        WValue out = value();
        skip();
        return out;
    }

  private:
    const std::string& text_;
    size_t pos_ = 0;

    void skip() {
        while (pos_ < text_.size() && std::isspace(static_cast<unsigned char>(text_[pos_]))) ++pos_;
    }
    char peek() const { return pos_ < text_.size() ? text_[pos_] : '\0'; }
    char take() {
        if (pos_ >= text_.size()) throw std::runtime_error("unexpected end of JSON");
        return text_[pos_++];
    }
    void expect(char c) {
        skip();
        if (take() != c) throw std::runtime_error(std::string("expected `") + c + "` in JSON");
    }
    WValue value() {
        skip();
        char c = peek();
        if (c == '{') return object();
        if (c == '[') return array();
        if (c == '"') return WValue::str(string());
        if (c == 't') { literal("true"); return WValue::boolean(true); }
        if (c == 'f') { literal("false"); return WValue::boolean(false); }
        if (c == 'n') { literal("null"); return WValue::nil(); }
        return number();
    }
    void literal(const char* word) {
        size_t len = std::strlen(word);
        if (text_.compare(pos_, len, word) != 0) throw std::runtime_error("invalid JSON literal");
        pos_ += len;
    }
    std::string string() {
        expect('"');
        std::string out;
        while (true) {
            char c = take();
            if (c == '"') break;
            if (c != '\\') { out += c; continue; }
            char esc = take();
            switch (esc) {
                case '"': out += '"'; break;
                case '\\': out += '\\'; break;
                case '/': out += '/'; break;
                case 'b': out += '\b'; break;
                case 'f': out += '\f'; break;
                case 'n': out += '\n'; break;
                case 'r': out += '\r'; break;
                case 't': out += '\t'; break;
                case 'u': {
                    if (pos_ + 4 > text_.size()) throw std::runtime_error("bad unicode escape");
                    int code = std::stoi(text_.substr(pos_, 4), nullptr, 16);
                    pos_ += 4;
                    if (code < 128) out += static_cast<char>(code);
                    else out += '?';
                    break;
                }
                default: out += esc;
            }
        }
        return out;
    }
    WValue number() {
        size_t start = pos_;
        bool floating = false;
        if (peek() == '-') ++pos_;
        while (pos_ < text_.size()) {
            char c = text_[pos_];
            if (std::isdigit(static_cast<unsigned char>(c))) { ++pos_; continue; }
            if (c == '.' || c == 'e' || c == 'E' || c == '+' || c == '-') {
                floating = true;
                ++pos_;
                continue;
            }
            break;
        }
        std::string raw = text_.substr(start, pos_ - start);
        if (raw.empty()) throw std::runtime_error("invalid JSON number");
        if (floating) return WValue::floating(std::stod(raw));
        return WValue::integer(std::stoll(raw));
    }
    WValue array() {
        expect('[');
        WValue out = WValue::array();
        out.cls = "JsonArray";
        skip();
        if (peek() == ']') { ++pos_; return out; }
        while (true) {
            out.arr->push_back(value());
            skip();
            char c = take();
            if (c == ']') break;
            if (c != ',') throw std::runtime_error("expected `,` or `]` in JSON array");
        }
        return out;
    }
    WValue object() {
        expect('{');
        WValue out = WValue::object("Json");
        skip();
        if (peek() == '}') { ++pos_; return out; }
        while (true) {
            skip();
            std::string key = string();
            expect(':');
            (*out.obj)[key] = value();
            skip();
            char c = take();
            if (c == '}') break;
            if (c != ',') throw std::runtime_error("expected `,` or `}` in JSON object");
        }
        return out;
    }
};

inline WValue w_json_parse(const std::string& text) { return WJsonParser(text).parse(); }

inline WValue w_yaml_parse(const std::string& text) {
    WValue out = WValue::object("Json");
    std::istringstream lines(text);
    std::string line;
    while (std::getline(lines, line)) {
        auto first = line.find_first_not_of(" \t\r");
        if (first == std::string::npos) continue;
        line = line.substr(first);
        if (line.empty() || line[0] == '#') continue;
        auto colon = line.find(':');
        if (colon == std::string::npos) continue;
        std::string key = line.substr(0, colon);
        std::string value = line.substr(colon + 1);
        while (!key.empty() && (key.back() == ' ' || key.back() == '\t')) key.pop_back();
        auto start = value.find_first_not_of(" \t");
        value = start == std::string::npos ? "" : value.substr(start);
        while (!value.empty() && (value.back() == ' ' || value.back() == '\t' || value.back() == '\r')) value.pop_back();
        WValue parsed;
        if (value == "true") parsed = WValue::boolean(true);
        else if (value == "false") parsed = WValue::boolean(false);
        else if (value == "null" || value.empty()) parsed = WValue::nil();
        else {
            bool numeric = !value.empty();
            for (char c : value) {
                if (!std::isdigit(static_cast<unsigned char>(c)) && c != '-' && c != '+' && c != '.') {
                    numeric = false;
                    break;
                }
            }
            if (numeric) {
                parsed = value.find('.') == std::string::npos
                    ? WValue::integer(std::stoll(value))
                    : WValue::floating(std::stod(value));
            } else {
                if (value.size() >= 2 && (value.front() == '"' || value.front() == '\'')) {
                    value = value.substr(1, value.size() - 2);
                }
                parsed = WValue::str(value);
            }
        }
        (*out.obj)[key] = parsed;
    }
    return out;
}

inline std::string w_trim_copy(std::string text) {
    auto begin = text.find_first_not_of(" \t\r\n");
    if (begin == std::string::npos) return "";
    auto end = text.find_last_not_of(" \t\r\n");
    return text.substr(begin, end - begin + 1);
}

inline WValue w_args_array();

// Metadata is emitted by wang2cpp for every class, field, method and global
// that carries annotations. Defining these in the generated unit keeps the
// runtime header self-contained.
std::string w_meta_kind(const std::string& target);
WValue w_meta_fields(const std::string& target);
WValue w_meta_annotations(const std::string& target);
bool w_meta_has(const std::string& target, const std::string& annotation);
std::string w_meta_get(const std::string& target, const std::string& annotation, const std::string& key);
std::string w_meta_field_type(const std::string& target, const std::string& field);
WValue w_meta_field_annotations(const std::string& target, const std::string& field);
std::string w_meta_field_get(const std::string& target, const std::string& field, const std::string& annotation, const std::string& key);

inline WValue w_builtin(const std::string& name, std::vector<WValue> args) {
    auto text = [&](size_t i) { return i < args.size() ? w_display(args[i]) : std::string(); };
    if (name == "io.print" || name == "io.println" || name == "io.eprintln") {
        std::string out = text(0);
        if (name != "io.print") out += "\n";
        if (name == "io.eprintln") w_eprint_text(out);
        else w_print_text(out);
        return WValue::nil();
    }
    if (name == "io.read_line") {
        std::string line;
        if (!std::getline(std::cin, line)) return WValue::str("");
        return WValue::str(line);
    }
    if (name == "io.flush") { std::cout.flush(); return WValue::nil(); }
    if (name == "math.abs") return WValue::floating(std::fabs(w_as_double(args[0])));
    if (name == "math.sqrt") return WValue::floating(std::sqrt(w_as_double(args[0])));
    if (name == "math.floor") return WValue::floating(std::floor(w_as_double(args[0])));
    if (name == "math.ceil") return WValue::floating(std::ceil(w_as_double(args[0])));
    if (name == "math.round") return WValue::floating(std::round(w_as_double(args[0])));
    if (name == "math.sin") return WValue::floating(std::sin(w_as_double(args[0])));
    if (name == "math.cos") return WValue::floating(std::cos(w_as_double(args[0])));
    if (name == "math.tan") return WValue::floating(std::tan(w_as_double(args[0])));
    if (name == "math.log") return WValue::floating(std::log(w_as_double(args[0])));
    if (name == "math.exp") return WValue::floating(std::exp(w_as_double(args[0])));
    if (name == "math.atan2") return WValue::floating(std::atan2(w_as_double(args[0]), w_as_double(args[1])));
    if (name == "math.pow") return WValue::floating(std::pow(w_as_double(args[0]), w_as_double(args[1])));
    if (name == "math.min") return WValue::floating(std::min(w_as_double(args[0]), w_as_double(args[1])));
    if (name == "math.max") return WValue::floating(std::max(w_as_double(args[0]), w_as_double(args[1])));
    if (name == "math.iabs") return WValue::integer(std::llabs(w_as_int(args[0])));
    if (name == "math.imin") return WValue::integer(std::min(w_as_int(args[0]), w_as_int(args[1])));
    if (name == "math.imax") return WValue::integer(std::max(w_as_int(args[0]), w_as_int(args[1])));
    if (name == "math.pi") return WValue::floating(3.14159265358979323846);
    if (name == "math.random") {
        static std::mt19937_64 rng(std::random_device{}());
        return WValue::floating(std::uniform_real_distribution<double>(0.0, 1.0)(rng));
    }
    if (name == "time.now_ms") {
        auto now = std::chrono::system_clock::now().time_since_epoch();
        return WValue::integer(std::chrono::duration_cast<std::chrono::milliseconds>(now).count());
    }
    if (name == "time.sleep_ms") {
        std::this_thread::sleep_for(std::chrono::milliseconds(std::max<long long>(0, w_as_int(args[0]))));
        return WValue::nil();
    }
    if (name == "random.int") {
        static std::mt19937_64 rng(std::random_device{}());
        long long lo = w_as_int(args[0]);
        long long hi = w_as_int(args[1]);
        if (hi <= lo) return WValue::integer(lo);
        return WValue::integer(std::uniform_int_distribution<long long>(lo, hi - 1)(rng));
    }
    if (name == "random.float") {
        static std::mt19937_64 rng(std::random_device{}());
        return WValue::floating(std::uniform_real_distribution<double>(0.0, 1.0)(rng));
    }
    if (name == "len") {
        WValue v = args[0];
        if (v.kind == WValue::Kind::Array) return WValue::integer(static_cast<long long>(v.arr->size()));
        if (v.kind == WValue::Kind::Str) return WValue::integer(static_cast<long long>(v.s.size()));
        if (v.kind == WValue::Kind::Object) return WValue::integer(static_cast<long long>(v.obj->size()));
        throw std::runtime_error("len() expects a string, array, map or object");
    }
    if (name == "to_string") return WValue::str(text(0));
    if (name == "parse_i32" || name == "parse_i64") return WValue::integer(w_as_int(args[0]));
    if (name == "parse_f64") return WValue::floating(w_as_double(args[0]));
    if (name == "panic") throw std::runtime_error(text(0));
    if (name == "assert") {
        if (!w_truth(args[0])) throw std::runtime_error("assertion failed");
        return WValue::nil();
    }
    if (name == "assert_eq") {
        if (!w_equal(args[0], args[1])) {
            throw std::runtime_error("assertion failed: `" + w_display(args[0]) + "` != `" + w_display(args[1]) + "`");
        }
        return WValue::nil();
    }
    if (name == "list.new" || name == "set.new" || name == "queue.new") {
        WValue out = WValue::array();
        out.cls = name == "set.new" ? "Set" : (name == "queue.new" ? "Queue" : "List");
        return out;
    }
    if (name == "json.parse") return w_json_parse(text(0));
    if (name == "json.stringify") return WValue::str(w_json_write(args[0], 0, 0));
    if (name == "json.pretty") return WValue::str(w_json_write(args[0], 2, 0));
    if (name == "json.get") return w_field(args[0], text(1));
    if (name == "json.has") {
        const WValue& json = args[0];
        return WValue::boolean(json.kind == WValue::Kind::Object && json.obj->count(text(1)) != 0);
    }
    if (name == "json.as_string") {
        return WValue::str(args[0].kind == WValue::Kind::Str ? args[0].s : w_display(args[0]));
    }
    if (name == "json.as_i64") return WValue::integer(w_as_int(args[0]));
    if (name == "json.as_f64") return WValue::floating(w_as_double(args[0]));
    if (name == "json.as_bool") return WValue::boolean(args[0].kind == WValue::Kind::Bool && args[0].b);
    if (name == "json.type") {
        if (args[0].is_nil()) return WValue::str("null");
        if (args[0].kind == WValue::Kind::Bool) return WValue::str("bool");
        if (args[0].is_number()) return WValue::str("number");
        if (args[0].kind == WValue::Kind::Str) return WValue::str("string");
        if (args[0].kind == WValue::Kind::Array) return WValue::str("array");
        return WValue::str("object");
    }
    if (name == "json.len") {
        if (args[0].kind == WValue::Kind::Array) return WValue::integer(static_cast<long long>(args[0].arr->size()));
        if (args[0].kind == WValue::Kind::Object) return WValue::integer(static_cast<long long>(args[0].obj->size()));
        if (args[0].kind == WValue::Kind::Str) return WValue::integer(static_cast<long long>(args[0].s.size()));
        return WValue::integer(0);
    }
    if (name == "json.keys") {
        WValue out = WValue::array();
        if (args[0].kind == WValue::Kind::Object) {
            for (const auto& [key, value] : *args[0].obj) out.arr->push_back(WValue::str(key));
        }
        return out;
    }
    if (name == "json.array") return WValue::array();
    if (name == "json.object") return WValue::object("Json");
    if (name == "json.null") return WValue::nil();
    if (name == "json.from_string") return args[0];
    if (name == "json.from_i64") return WValue::integer(w_as_int(args[0]));
    if (name == "json.from_f64") return WValue::floating(w_as_double(args[0]));
    if (name == "json.from_bool") return WValue::boolean(args[0].kind == WValue::Kind::Bool && args[0].b);
    if (name == "yaml.parse") return w_yaml_parse(text(0));
    if (name == "yaml.stringify") return WValue::str(w_json_write(args[0], 0, 0));
    if (name == "map.new") return WValue::object("Map");
    if (name == "os.args") return w_args_array();
    if (name == "reflect.kind") return WValue::str(w_meta_kind(text(0)));
    if (name == "reflect.fields") return w_meta_fields(text(0));
    if (name == "reflect.annotations") return w_meta_annotations(text(0));
    if (name == "reflect.has") return WValue::boolean(w_meta_has(text(0), text(1)));
    if (name == "reflect.get") return WValue::str(w_meta_get(text(0), text(1), text(2)));
    if (name == "reflect.field_type") return WValue::str(w_meta_field_type(text(0), text(1)));
    if (name == "reflect.field_annotations") return w_meta_field_annotations(text(0), text(1));
    if (name == "reflect.field_get") {
        return WValue::str(w_meta_field_get(text(0), text(1), text(2), text(3)));
    }
    if (name == "os.platform") {
#if defined(_WIN32)
        return WValue::str("windows");
#elif defined(__APPLE__)
        return WValue::str("macos");
#else
        return WValue::str("linux");
#endif
    }
    if (name == "fs.exists") return WValue::boolean(std::filesystem::exists(text(0)));
    if (name == "fs.read_to_string") {
        std::ifstream in(text(0), std::ios::binary);
        std::ostringstream out;
        out << in.rdbuf();
        return WValue::str(out.str());
    }
    if (name == "fs.write_string") {
        std::ofstream out(text(0), std::ios::binary);
        out << text(1);
        return WValue::nil();
    }
    if (name == "fs.cwd") return WValue::str(std::filesystem::current_path().string());
    throw std::runtime_error("builtin `" + name + "` is not implemented by the wang2cpp runtime yet");
}

inline std::vector<std::thread>& w_threads() {
    static std::vector<std::thread> threads;
    return threads;
}

inline void w_spawn(std::function<void()> fn) { w_threads().emplace_back(std::move(fn)); }

inline void w_join_all() {
    for (auto& thread : w_threads()) {
        if (thread.joinable()) thread.join();
    }
    w_threads().clear();
}

inline std::vector<std::string> w_args;
inline void w_set_args(int argc, char** argv) {
    w_args.clear();
    for (int i = 1; i < argc; ++i) w_args.push_back(argv[i]);
}
inline WValue w_args_array() {
    WValue out = WValue::array();
    for (const auto& arg : w_args) out.arr->push_back(WValue::str(arg));
    return out;
}

}  // namespace wang
