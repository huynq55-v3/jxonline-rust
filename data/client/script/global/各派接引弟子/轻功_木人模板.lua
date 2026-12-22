-- Mộc Nhân luyện Khinh Công (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

function learn()
	if GetTask(33) == 6 then
		SetTaskTemp(30, GetTaskTemp(30) + 1)
	end
end
