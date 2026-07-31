use std::collections::VecDeque;

/// Ring Buffer بحجم ثابت — يُسقط أقدم سطر عند الامتلاء
///
/// يستخدم `VecDeque` داخلياً لكفاءة O(1) عند الإضافة والحذف من الطرفين.
pub struct RingBuffer<T> {
    data:     VecDeque<T>,
    capacity: usize,
}

#[allow(dead_code)]
impl<T: Clone> RingBuffer<T> {
    /// ينشئ buffer جديد بسعة `capacity` سطر
    pub fn new(capacity: usize) -> Self {
        Self {
            data:     VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    /// يُضيف عنصراً. إذا امتلأ الـ buffer يُزيل الأقدم تلقائياً.
    pub fn push(&mut self, item: T) {
        if self.data.len() >= self.capacity {
            self.data.pop_front(); // أُسقط الأقدم
        }
        self.data.push_back(item);
    }

    /// يُعيد iterator على **آخر n عنصر** (الأحدث)
    pub fn iter_recent(&self, n: usize) -> impl Iterator<Item = &T> {
        let skip = self.data.len().saturating_sub(n);
        self.data.iter().skip(skip)
    }

    /// يُعيد جميع العناصر للعرض في الـ GUI
    pub fn iter_all(&self) -> impl Iterator<Item = &T> {
        self.data.iter()
    }

    /// يُفرّغ ويُعيد جميع العناصر (للإرسال عبر Webhook)
    pub fn drain_all(&mut self) -> Vec<T> {
        self.data.drain(..).collect()
    }

    /// عدد العناصر الحالية
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// سعة الـ buffer
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// يمسح جميع العناصر
    pub fn clear(&mut self) {
        self.data.clear();
    }
}
