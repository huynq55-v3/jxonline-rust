-- Bao Cát luyện Khinh Công (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

function learn()
	if GetTask(33) == 4 then
		SetTaskTemp(29, GetTaskTemp(29) + 1)
	end
end
