#include <cstdio>
#include <mutex>
#include <thread>
#include <vector>

int counter = 0;
std::mutex mtx;

void worker(int n) {
    for (int i = 0; i < n; i++) {
        std::lock_guard<std::mutex> lock(mtx);
        counter++;
    }
}

int main() {
    const int N = 1000;
    std::vector<std::thread> threads;
    for (int w = 0; w < 4; w++) threads.emplace_back(worker, N);
    for (auto& t : threads) t.join();
    std::printf("count=%d\n", counter);
    return 0;
}
